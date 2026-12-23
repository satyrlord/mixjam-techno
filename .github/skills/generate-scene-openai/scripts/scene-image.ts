import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { lstat, mkdir, readFile, realpath, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs, parseEnv } from 'node:util';
import { inflateSync } from 'node:zlib';
import {
  ALLOWED_FLARE_SIZES,
  MODEL,
  assertFlareAsset,
  buildFlareRequest,
  sendFlareRequest,
  type AssetRole,
  type ReferenceImage,
} from './openai-api.ts';

interface ImageSize {
  width: number;
  height: number;
}

interface RouteOptions {
  assetRole?: string;
  background?: string;
}

interface ImageFacts {
  sha256: string;
  width: number;
  height: number;
  bytes: number;
  format: 'png';
  colorType: number;
  hasAlpha: boolean;
}

export { ALLOWED_FLARE_SIZES, MODEL };

const REPO = fileURLToPath(new URL('../../../../', import.meta.url));
const PNG_SIG = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);

const sha256 = (bytes: Buffer | string) => createHash('sha256').update(bytes).digest('hex');
const nonempty = (value: unknown): value is string =>
  typeof value === 'string' && value.trim().length > 0;
const writeJson = (file: string, data: unknown) =>
  writeFile(file, `${JSON.stringify(data, null, 2)}\n`, { flag: 'wx' });

async function requireUnusedPath(file: string) {
  try {
    await lstat(file);
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === 'ENOENT') return;
    throw error;
  }
  throw new Error(
    'The output path is in use. Use a different output path for each run and its evidence.',
  );
}

function imageDimensions(size: string) {
  const match = /^(\d+)x(\d+)$/u.exec(size);
  if (!match) throw new Error('Use WIDTHxHEIGHT for the requested size.');
  const width = Number(match[1]);
  const height = Number(match[2]);
  if (!Number.isSafeInteger(width * height) || width < 1 || height < 1) {
    throw new Error('Use positive integer image dimensions.');
  }
  return { width, height, pixels: width * height };
}

function assertBackground(background?: string) {
  if (background !== undefined && !['opaque', 'transparent', 'auto'].includes(background)) {
    throw new Error('Use opaque, transparent, or auto for the background.');
  }
}

export function selectRoute(
  size = '3840x2160',
  { assetRole = 'other', background }: RouteOptions = {},
) {
  assertBackground(background);
  if (!['scene-background', 'gate-patch', 'other'].includes(assetRole)) {
    throw new Error('Use scene-background, gate-patch, or other for the asset role.');
  }
  const { width, height, pixels } = imageDimensions(size);
  const needsApi = assetRole === 'scene-background';
  if (needsApi) assertFlareAsset(assetRole, size, background);
  return {
    assetRole: assetRole as AssetRole,
    width,
    height,
    pixels,
    route: needsApi ? ('api' as const) : ('internal' as const),
  };
}

function assertApiRoute(size: string, options: RouteOptions) {
  const plan = selectRoute(size, options);
  if (plan.route === 'internal') {
    throw new Error(
      'Use the image-generator subagent for this asset. No API request is permitted. Only explicit opaque 2560x1440 or 3840x2160 scene-background assets can use Flare.',
    );
  }
  return plan;
}

function git(args: string[], cwd: string) {
  return execFileSync('git', args, {
    cwd,
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'pipe'],
  }).trim();
}

// The environment variable wins, so that the key does not have to be in a file.
export async function readApiKey(repo = REPO, variables: NodeJS.ProcessEnv = process.env) {
  const variable = variables.OPENAI_API_KEY;
  if (nonempty(variable)) return variable.trim();
  if (git(['ls-files', '--', '.env.local'], repo)) {
    throw new Error('The environment file must be untracked.');
  }
  try {
    git(['check-ignore', '-q', '--', '.env.local'], repo);
  } catch {
    throw new Error('The environment file must be ignored.');
  }
  let env: NodeJS.Dict<string>;
  try {
    env = parseEnv(await readFile(path.join(repo, '.env.local'), 'utf8'));
  } catch {
    throw new Error('Cannot read the local environment file.');
  }
  const key = env.OPENAI_API_KEY;
  if (!nonempty(key)) throw new Error('The local OPENAI_API_KEY is missing.');
  return key.trim();
}

// Resolve existing ancestors to prevent writes through a junction outside tmp.
async function temporaryPath(value: string) {
  const target = path.resolve(value);
  const root = path.join(await realpath(REPO), 'tmp');
  let ancestor = path.dirname(target);
  const suffix = [path.basename(target)];
  while (true) {
    try {
      ancestor = await realpath(ancestor);
      break;
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code !== 'ENOENT') throw error;
      suffix.unshift(path.basename(ancestor));
      const parent = path.dirname(ancestor);
      if (parent === ancestor) throw error;
      ancestor = parent;
    }
  }
  const resolved = path.join(ancestor, ...suffix);
  const relative = path.relative(root, resolved);
  if (
    !relative ||
    relative === '..' ||
    relative.startsWith(`..${path.sep}`) ||
    path.isAbsolute(relative)
  ) {
    throw new Error('Write generated files inside the repository tmp directory.');
  }
  return resolved;
}

function parsePng(bytes: Buffer): {
  width: number;
  height: number;
  colorType: number;
  hasAlpha: boolean;
} {
  if (bytes.length < 33 || !bytes.subarray(0, 8).equals(PNG_SIG)) {
    throw new Error('The file is not a valid PNG.');
  }
  let offset = 8;
  let width = 0;
  let height = 0;
  let colorType = -1;
  let sawIend = false;
  const idatChunks: Buffer[] = [];

  while (offset + 12 <= bytes.length) {
    const length = bytes.readUInt32BE(offset);
    const chunkType = bytes.subarray(offset + 4, offset + 8).toString('ascii');
    const dataStart = offset + 8;
    const dataEnd = dataStart + length;
    if (dataEnd + 4 > bytes.length) {
      throw new Error('The PNG chunk stream is truncated.');
    }
    if (chunkType === 'IHDR') {
      if (length !== 13) throw new Error('The PNG IHDR chunk has an invalid length.');
      width = bytes.readUInt32BE(dataStart);
      height = bytes.readUInt32BE(dataStart + 4);
      colorType = bytes[dataStart + 9];
    } else if (chunkType === 'IDAT') {
      idatChunks.push(bytes.subarray(dataStart, dataEnd));
    } else if (chunkType === 'acTL') {
      throw new Error('Animated PNG files are not supported.');
    } else if (chunkType === 'IEND') {
      sawIend = true;
      break;
    }
    offset = dataEnd + 4;
  }

  if (width < 1 || height < 1 || colorType < 0 || !sawIend || idatChunks.length === 0) {
    throw new Error('The PNG is missing required IHDR, IDAT, or IEND chunks.');
  }
  inflateSync(Buffer.concat(idatChunks));
  return { width, height, colorType, hasAlpha: colorType === 4 || colorType === 6 };
}

function parseJpeg(bytes: Buffer): { width: number; height: number } {
  if (bytes.length < 4 || bytes[0] !== 0xff || bytes[1] !== 0xd8) {
    throw new Error('The file is not a valid JPEG.');
  }
  let offset = 2;
  while (offset + 4 < bytes.length) {
    if (bytes[offset] !== 0xff) {
      offset += 1;
      continue;
    }
    const marker = bytes[offset + 1];
    offset += 2;
    if (marker === 0xd9 || marker === 0xda) break;
    if (marker === 0x01 || (marker >= 0xd0 && marker <= 0xd7)) continue;
    const length = bytes.readUInt16BE(offset);
    if (length < 2 || offset + length > bytes.length) break;
    const isSof =
      (marker >= 0xc0 && marker <= 0xc3) ||
      (marker >= 0xc5 && marker <= 0xc7) ||
      (marker >= 0xc9 && marker <= 0xcb) ||
      (marker >= 0xcd && marker <= 0xcf);
    if (isSof && length >= 7) {
      const height = bytes.readUInt16BE(offset + 3);
      const width = bytes.readUInt16BE(offset + 5);
      if (width > 0 && height > 0) return { width, height };
    }
    offset += length;
  }
  throw new Error('Could not read JPEG dimensions.');
}

function parseWebp(bytes: Buffer): { width: number; height: number } {
  if (
    bytes.length < 30 ||
    bytes.subarray(0, 4).toString('ascii') !== 'RIFF' ||
    bytes.subarray(8, 12).toString('ascii') !== 'WEBP'
  ) {
    throw new Error('The file is not a valid WebP.');
  }
  const chunk = bytes.subarray(12, 16).toString('ascii');
  if (chunk === 'VP8X') {
    const flags = bytes[20];
    if ((flags & 0x02) !== 0) throw new Error('Animated WebP references are not supported.');
    const width = 1 + (bytes[24] | (bytes[25] << 8) | (bytes[26] << 16));
    const height = 1 + (bytes[27] | (bytes[28] << 8) | (bytes[29] << 16));
    return { width, height };
  }
  if (chunk === 'VP8 ') {
    const width = bytes.readUInt16LE(26) & 0x3fff;
    const height = bytes.readUInt16LE(28) & 0x3fff;
    return { width, height };
  }
  if (chunk === 'VP8L') {
    const bits = bytes.readUInt32LE(21);
    const width = (bits & 0x3fff) + 1;
    const height = ((bits >> 14) & 0x3fff) + 1;
    return { width, height };
  }
  throw new Error('Unsupported WebP chunk layout.');
}

function inspectReferenceBytes(bytes: Buffer): {
  format: 'png' | 'jpeg' | 'webp';
  width: number;
  height: number;
} {
  if (bytes.length >= 8 && bytes.subarray(0, 8).equals(PNG_SIG)) {
    const { width, height } = parsePng(bytes);
    return { format: 'png', width, height };
  }
  if (bytes.length >= 4 && bytes[0] === 0xff && bytes[1] === 0xd8) {
    const { width, height } = parseJpeg(bytes);
    return { format: 'jpeg', width, height };
  }
  if (
    bytes.length >= 12 &&
    bytes.subarray(0, 4).toString('ascii') === 'RIFF' &&
    bytes.subarray(8, 12).toString('ascii') === 'WEBP'
  ) {
    const { width, height } = parseWebp(bytes);
    return { format: 'webp', width, height };
  }
  throw new Error('Use static PNG, JPEG, or WebP references.');
}

export async function inspectInputs(promptFile: string, references: string[] = []) {
  const prompt = await readFile(promptFile, 'utf8');
  if (!nonempty(prompt)) throw new Error('The generation prompt is empty.');
  if (references.length > 16) throw new Error('Use no more than 16 reference images.');

  const inputs: { sha256: string; width: number; height: number; format: string }[] = [];
  const referenceImages: ReferenceImage[] = [];
  for (const file of references) {
    const bytes = await readFile(file);
    if (bytes.length === 0 || bytes.length >= 50_000_000) {
      throw new Error('Each reference must be a non-empty image smaller than 50 MB.');
    }
    const meta = inspectReferenceBytes(bytes);
    inputs.push({
      sha256: sha256(bytes),
      width: meta.width,
      height: meta.height,
      format: meta.format,
    });
    referenceImages.push({ bytes, format: meta.format });
  }
  return { promptSha256: sha256(prompt), references: inputs, promptText: prompt, referenceImages };
}

export function inspectPngBytes(bytes: Buffer, expectedSize?: ImageSize): ImageFacts {
  const parsed = parsePng(bytes);
  if (expectedSize && (parsed.width !== expectedSize.width || parsed.height !== expectedSize.height)) {
    throw new Error(
      `The image must be a ${expectedSize.width}x${expectedSize.height} PNG. The image is a ${parsed.width}x${parsed.height} png.`,
    );
  }
  return {
    sha256: sha256(bytes),
    width: parsed.width,
    height: parsed.height,
    bytes: bytes.length,
    format: 'png',
    colorType: parsed.colorType,
    hasAlpha: parsed.hasAlpha,
  };
}

async function main() {
  const [command, ...args] = process.argv.slice(2);
  const { values } = parseArgs({
    args,
    options: {
      prompt: { type: 'string' },
      reference: { type: 'string', multiple: true },
      out: { type: 'string' },
      input: { type: 'string' },
      'asset-role': { type: 'string' },
      size: { type: 'string' },
      background: { type: 'string' },
      'dry-run': { type: 'boolean' },
    },
  });

  const allowed = {
    plan: ['size', 'background', 'asset-role'],
    generate: ['prompt', 'reference', 'out', 'asset-role', 'size', 'background', 'dry-run'],
    inspect: ['input', 'size'],
  }[command];

  if (!allowed || Object.keys(values).some((key) => !allowed.includes(key))) {
    throw new Error('Use a documented scene helper command and its arguments.');
  }

  const size = values.size ?? '3840x2160';
  const routeOptions = { background: values.background, assetRole: values['asset-role'] };
  assertBackground(values.background);

  if (command === 'plan') {
    const plan = selectRoute(size, routeOptions);
    console.log(JSON.stringify(plan));
    return;
  }

  if (command === 'inspect' && values.input) {
    const expectedSize = values.size ? imageDimensions(values.size) : undefined;
    const facts = inspectPngBytes(await readFile(values.input), expectedSize);
    console.log(JSON.stringify(facts));
    return;
  }

  if (command === 'generate' && values.prompt && values.out) {
    const plan = selectRoute(size, routeOptions);
    if (plan.route === 'internal' && values['dry-run']) {
      console.log(JSON.stringify({ ...plan, networkRequest: false }));
      return;
    }
    assertApiRoute(size, routeOptions);
    const out = await temporaryPath(values.out);
    await requireUnusedPath(out);
    const { promptText, referenceImages, ...inputs } = await inspectInputs(
      values.prompt,
      values.reference,
    );
    const request = buildFlareRequest({
      promptText,
      referenceImages,
      size,
      assetRole: routeOptions.assetRole as AssetRole | undefined,
      background: values.background,
    });
    const record = {
      model: MODEL,
      assetRole: request.assetRole,
      requestedSize: size,
      quality: 'high',
      outputFormat: 'png',
      background: values.background,
      inputMode: referenceImages.length ? 'edit' : 'text',
      endpoint: request.endpoint,
      ...inputs,
    };

    if (values['dry-run']) {
      console.log(
        JSON.stringify({
          ...plan,
          ...record,
          referenceCount: inputs.references.length,
          requestConstructed: true,
          networkRequest: false,
        }),
      );
      return;
    }

    const key = await readApiKey();
    await mkdir(path.dirname(out), { recursive: true });
    await mkdir(out); // An existing run must never cause another paid request.
    await writeJson(path.join(out, 'request-record.json'), {
      ...record,
      createdAt: new Date().toISOString(),
    });
    const statusPath = path.join(out, 'status.json');
    const writeStatus = (data: Record<string, unknown>) =>
      writeFile(statusPath, `${JSON.stringify(data, null, 2)}\n`);
    await writeStatus({ state: 'request-started', automaticRetries: 0 });

    const output = path.join(out, 'candidate.png');
    let bytes: Buffer;
    try {
      bytes = await sendFlareRequest(request, key);
    } catch (error) {
      const failure = error as { code?: string; status?: number };
      await writeStatus({
        state: 'request-failed',
        code: failure.code ?? 'local-error',
        ...(failure.status ? { httpStatus: failure.status } : {}),
        automaticRetries: 0,
      });
      throw error;
    }

    await writeFile(output, bytes, { flag: 'wx' });
    await writeJson(path.join(out, 'generation.json'), { ...record, sourceSha256: sha256(bytes) });
    await writeStatus({
      state: 'response-saved',
      sourceSha256: sha256(bytes),
      automaticRetries: 0,
    });

    let facts: ImageFacts;
    try {
      facts = inspectPngBytes(bytes, plan);
    } catch {
      await writeStatus({
        state: 'candidate-invalid',
        code: 'dimensions-or-decode',
        automaticRetries: 0,
      });
      throw new Error(
        'The saved candidate failed dimension or decode checks. Before a new request, examine the saved candidate.',
      );
    }

    await writeJson(path.join(out, 'inspection.json'), facts);
    await writeStatus({ state: 'visual-review-required', automaticRetries: 0 });
    console.log(JSON.stringify({ candidate: output, ...facts, visualReview: 'required' }));
    return;
  }

  throw new Error('Necessary arguments are missing. Read the API procedure of the skill.');
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error instanceof Error ? error.message : 'The scene helper failed.');
    process.exitCode = 1;
  });
}
