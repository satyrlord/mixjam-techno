"""Train the native MixJam Visualizer director. No recordings go in the model."""
import argparse
import csv
import hashlib
import json
import os
from pathlib import Path
import re
import wave

os.environ["OPENBLAS_NUM_THREADS"] = "1"
import numpy as np
from scipy.optimize import minimize
from scipy.special import log_softmax
import calls
import ambience

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
ASSETS = ROOT / "assets/visualizer"
CATALOG = json.loads((ASSETS / "scene-tags.json").read_text(encoding="utf-8"))
TAGS = sorted(CATALOG["tags"])
EVENTS = ["nature", "water", "urban", "music"]
ROLES = ["rhythm", "bass", "pad", "lead", "voice"]
GATES = [10, 65, 54, 0, 67, 57, 11, 71, 59, 3, 73, 55, 12, 75, 56, 13, 58]
HOLD = [16, 32, 64]
HIDDEN = 48


def softmax(z):
    p = np.exp(z - z.max(axis=1, keepdims=True))
    return p / p.sum(axis=1, keepdims=True)


def add_corrections(data, path):
    """Include reviewed source labels. Never put a test source into training."""
    from collect_audio import source_hash, extract

    rows = []
    seen = set(data["group"])
    for row in json.loads(path.read_text(encoding="utf-8-sig")):
        if row["label"] not in EVENTS:
            raise ValueError("Invalid corrected sound class.")
        if row.get("feedback"):
            raise ValueError("Use augment_audio.py to prepare feedback recordings.")
        with wave.open(row["wav"]) as wav:
            key = source_hash(wav)
            if row.get("sha256", key) != key:
                raise ValueError("The correction does not match the recorded PCM hash.")
            if key in seen:
                raise ValueError("Correction duplicates a reserved source.")
            seen.add(key)
            step = 4 * wav.getframerate()
            for offset in range(0, wav.getnframes(), step):
                x = extract(wav, offset, min(step, wav.getnframes()-offset))
                if x is not None:
                    rows.append((x, row["label"], key, "train"))
    print(len(rows), "correction crops")
    if not rows:
        return dict(data)
    return {k: np.concatenate([data[k], v]) for k, v in
            zip(["x", "y", "group", "split"], zip(*rows), strict=True)}


def fit_encoder(data):
    """Fit the sound input layer with source-balanced cross entropy and Adam."""
    train = data["split"] == "train"
    feedback = data["split"] == "feedback"
    if not set(data["split"]) <= {"train", "feedback", "test"}:
        raise ValueError("Invalid audio split.")
    if (set(data["group"][train]) & set(data["group"][~train]) or
            set(data["group"][feedback]) & set(data["group"][data["split"] == "test"])):
        raise ValueError("A recording occurs on both sides of the split.")
    x = data["x"][train].astype(float)
    if x.shape[1:] != (64,) or not np.isfinite(x).all():
        raise ValueError("Expected 64 finite values per crop.")
    labels = data["y"][train]
    y = np.eye(4)[[EVENTS.index(c) for c in labels]]
    _, index, n = np.unique(data["group"][train], return_inverse=True, return_counts=True)
    weight = 1.0 / np.sqrt(n[index])
    if set(labels) != set(EVENTS):
        raise ValueError("Supply all four sound classes.")
    share = (weight @ y) ** -0.75
    weight *= y @ share
    weight /= weight.mean()
    # Library names supply weak labels. Leave a small probability for
    # other classes, especially when music and ambience overlap.
    y = .98*y + .02/len(EVENTS)
    # Fold normalization into the first layer for the native player.
    mean, scale = x.mean(axis=0), np.maximum(x.std(axis=0), .025)
    x = (x - mean) / scale
    rng = np.random.default_rng(9456)
    params = [rng.normal(0, .12, (64, HIDDEN)), np.zeros(HIDDEN),
              rng.normal(0, .12, (HIDDEN, 4)), np.zeros(4)]
    w, b, v, c = params
    m, s = [[np.zeros_like(p) for p in params] for _ in range(2)]
    step = 0
    for _ in range(75):
        order = rng.permutation(len(x))
        for start in range(0, len(x), 64):
            step += 1
            ix = order[start:start + 64]
            batch = x[ix] + rng.normal(0, .08, (len(ix), 64))
            # Vary spectral tilt during training.
            batch[:, :32] += rng.normal(0, .15, (len(ix), 1))*np.linspace(-1, 1, 32)
            h = np.tanh(batch @ w + b)
            dy = (softmax(h @ v + c) - y[ix]) * weight[ix, None] / len(ix)
            dh = (dy @ v.T) * (1 - h*h)
            grads = [batch.T @ dh + .002*w, dh.sum(0), h.T @ dy + .002*v, dy.sum(0)]
            for j, (param, grad) in enumerate(zip(params, grads)):
                m[j] = .9*m[j] + .1*grad
                s[j] = .999*s[j] + .001*grad**2
                param -= .004*m[j]/(1-.9**step)/(np.sqrt(s[j]/(1-.999**step)) + 1e-8)
    w /= scale[:, None]
    encoder = w.T, b - mean @ w, v.T, c
    if feedback.any():
        return refine_events(encoder, data["x"][feedback], data["y"][feedback])
    return encoder


def refine_events(encoder, x, labels):
    """Take one small cross-entropy step on reviewed errors. Freeze the spectral layer."""
    w, b, v, c = encoder
    hidden = np.tanh(x @ w.T + b)
    target = np.eye(len(EVENTS))[[EVENTS.index(label) for label in labels]]
    error = target - softmax(hidden @ v.T + c)
    return w, b, v + .04 * error.T @ hidden / len(x), c + .04 * error.mean(axis=0)


def predict(encoder, x):
    w, b, v, c = encoder
    return softmax(np.tanh(x @ w.T + b) @ v.T + c)


def fit_field_recordings(data, manifest):
    """Adapt the event layer while retaining the base encoder's music responses."""
    keys = [r["key"] for r in manifest if r["split"] == "train"]
    field = np.isin(data["group"], keys)
    if not keys or set(data["group"][field]) != set(keys) or np.any(data["split"][field] != "train"):
        raise ValueError("Field labels must refer to training sources only.")
    base = {k: a[~field] for k, a in data.items()}
    w, b, v, c = fit_encoder(base)
    use = data["split"] != "test"
    x = data["x"][use].astype(float)
    y = np.eye(len(EVENTS))[[EVENTS.index(label) for label in data["y"][use]]]
    h = np.column_stack([np.tanh(x @ w.T + b), np.ones(len(x))])
    start = np.column_stack([v, c])
    target = np.where(field[use, None], .98*y + .02/len(EVENTS), softmax(h @ start.T))
    weights = np.where(field[use], 3.0, 1.0)
    layer = start.copy()
    for _ in range(90):
        diff = softmax(h @ layer.T) - target
        layer -= .25*((diff.T * weights) @ h / weights.sum() + .01*(layer-start))
    return w, b, layer[:, :-1], layer[:, -1]


def check_rate_groups(batch):
    keys = batch["group"]
    if any(batch[k].shape != (len(keys),) for k in ("group", "split", "y")):
        raise ValueError("Supply one source, split and label per crop.")
    if batch["x"].shape != (len(keys), 64) or not np.isfinite(batch["x"]).all():
        raise ValueError("Expected 64 finite values per crop.")
    if len(keys) % 4 or np.any(keys.reshape(-1, 4) != keys[::4, None]):
        raise ValueError("Each source crop needs four adjacent sample rates.")


def paired_crops(data, extra):
    """Keep four adjacent rate views together. Reserve feedback for the output layer."""
    use = data["split"] == "train"
    base = {k: a[use] for k, a in data.items()}
    check_rate_groups(base)
    check_rate_groups(extra)
    reserved = set(data["group"][data["split"] != "train"])
    reserved.update(data["group"][data["y"] == "music"])
    if not len(extra["group"]) or reserved.intersection(extra["group"]):
        raise ValueError("Use training field recordings only for the additional mixes.")
    if not set(extra["y"]) <= set(EVENTS[:3]) or set(extra["split"]) != {"train"}:
        raise ValueError("Invalid training field mix labels or split.")
    x, labels, keys = (np.concatenate([base[k], extra[k]]) for k in ("x", "y", "group"))
    if len(set(zip(keys, labels))) != len(set(keys)):
        raise ValueError("A field recording has conflicting labels.")
    return x.astype(float), labels, np.isin(keys, extra["group"])


def refine_field_mixes(encoder, data, extra):
    """Tune both audio layers on field mixes. Penalize variation across resampling."""
    x, labels, field = paired_crops(data, extra)
    target = np.eye(len(EVENTS))[[EVENTS.index(label) for label in labels]]
    target = .98 * target + .02 / len(EVENTS)
    # Retain most of the previous response on the original library.
    target[~field] = .75 * predict(encoder, x[~field]) + .25 * target[~field]
    center, scale = x.mean(axis=0), np.maximum(x.std(axis=0), .025)
    x = (x - center) / scale
    w, b, v, c = encoder
    initial = np.concatenate([(w*scale).ravel(), b + w @ center, v.ravel(), c])
    offsets = np.cumsum([w.size, b.size, v.size])

    def unpack(params):
        a, bias, out, shift = np.split(params, offsets)
        return a.reshape(w.shape), bias, out.reshape(v.shape), shift

    def objective(params):
        a, bias, out, shift = unpack(params)
        hidden = np.tanh(x @ a.T + bias)
        logits = hidden @ out.T + shift
        logp = log_softmax(logits, axis=1)
        paired = logits.reshape(-1, 4, len(EVENTS))
        deviations = (paired - paired.mean(axis=1, keepdims=True)).reshape(logits.shape)
        change = params - initial
        loss = -(target * logp).sum() + .3 * (deviations**2).sum() + 12.5 * (change @ change)
        error = np.exp(logp) - target + .6 * deviations
        dh = (error @ out) * (1 - hidden**2)
        grad = np.concatenate([(dh.T @ x).ravel(), dh.sum(0), (error.T @ hidden).ravel(), error.sum(0)])
        return loss, grad + 25 * change

    result = minimize(objective, initial, method="L-BFGS-B", jac=True)
    if not result.success:
        raise ValueError(f"Field recording training failed. {result.message}")
    fitted, bias, out, shift = unpack(result.x)
    fitted = fitted / scale
    return fitted, bias - fitted @ center, out, shift


def fit_roles(data, roles):
    """Fit the instrument output of the director to labeled training sources."""
    allowed = (data['split'] == 'train') & (data['y'] == 'music')
    if not set(roles) <= set(data['group'][allowed]) or set(roles.values()) != set(ROLES):
        raise ValueError("Supply all five roles using training music only.")
    use = allowed & np.isin(data['group'], list(roles))
    x = data['x'][use].astype(float)
    if x.shape[1:] != (64,) or not np.isfinite(x).all():
        raise ValueError("Expected 64 finite values per music crop.")
    keys, index, counts = np.unique(data['group'][use], return_inverse=True, return_counts=True)
    labels = [ROLES.index(roles[key]) for key in keys]
    target = np.eye(len(ROLES))[np.array(labels)[index]]
    # Each source has the same total influence within its role, including
    # alternate sample rates and recordings with more than one excerpt.
    weight = 1.0 / counts[index]
    weight *= target @ (len(keys) / len(ROLES) / (weight @ target))
    center = np.average(x, axis=0, weights=weight)
    scale = np.maximum(.025, np.sqrt(np.average((x-center)**2, axis=0, weights=weight)))
    design = np.column_stack([(x-center)/scale, np.ones(len(x))])

    # Fit the same five-way softmax used in playback. Regularize the
    # intercept too, so that sparse labels cannot dominate a quiet mix.
    def objective(params):
        logits = design @ params.reshape(-1, len(ROLES))
        logp = log_softmax(logits, axis=1)
        loss = -weight @ (target * logp).sum(axis=1) + .5 * (params @ params)
        grad = design.T @ ((np.exp(logp) - target) * weight[:, None])
        return loss, grad.ravel() + params

    initial = np.zeros(design.shape[1] * len(ROLES))
    result = minimize(objective, initial, method='L-BFGS-B', jac=True)
    if not result.success:
        raise ValueError(f"Music role training failed. {result.message}")
    fitted = result.x.reshape(-1, len(ROLES))
    matrix = fitted[:-1] / scale[:, None]
    return matrix.T, fitted[-1] - center @ matrix


def grid(e, b, size=3):
    # Overlapping basis functions interpolate sparse control demonstrations.
    axis = np.arange(size) / (size-1)
    return np.outer(np.maximum(0, 1-abs(axis-e)*(size-1)), np.maximum(0, 1-abs(axis-b)*(size-1))).ravel()


def demonstrations(path):
    names = re.findall(r'^\s*name: "([^"]+)"', (
        ROOT / "ui/src/visualizer/shaders/presets.rs").read_text(encoding="utf-8"), re.M)
    with path.open(encoding="utf-8-sig", newline="") as file:
        for row in csv.DictReader(file):
            e, bpm, speed = [float(row[k]) for k in ("energy", "bpm", "speed")]
            if not (0 <= e <= 1 and 60 <= bpm <= 180 and .65 <= speed <= 1.35):
                raise ValueError(f"Invalid demonstration {row}")
            gate = GATES.index(names.index(row["gate"]))
            hold = HOLD.index(int(row["hold"]))
            yield grid(e, (bpm-60)/120, 5), np.r_[np.eye(17)[gate], np.eye(3)[hold], speed]


def scene_vector(stem):
    profile = CATALOG["scenes"][stem]
    vector = np.zeros(23)
    for tag in profile["tags"]:
        vector[TAGS.index(tag)] = 1 / np.sqrt(len(profile["tags"]))
    vector[18 + ["calm", "mid", "peak"].index(profile["energy"])] = 1
    vector[21 + ["dark", "bright"].index(profile["brightness"])] = 1
    return vector


def fit_sound_scenes(weights, file, labels):
    # A tag can describe a minor detail. Learn which images feature the
    # sound's setting prominently from example / contrast pairs.
    with (HERE / file).open(encoding="utf-8", newline="") as stream:
        pairs = list(csv.DictReader(stream))
    for i, label in enumerate(labels):
        a = np.array([scene_vector(row["example"]) - scene_vector(row["contrast"])
                      for row in pairs if row["sound"] == label])
        initial = weights[i]
        initial += a.T @ np.linalg.solve(a @ a.T + 1.5*np.eye(len(a)), .85 - a @ initial)


def fit_policy(path, preferences):
    """Project one music context onto scene attributes and all travel controls."""
    examples = list(demonstrations(path))
    x, y = map(np.array, zip(*examples))
    if len(TAGS) != 18 or np.linalg.matrix_rank(x) < 25:
        raise ValueError("Check the tag vocabulary and energy / tempo coverage.")
    # Penalize abrupt changes between adjacent tempos and energy levels.
    lattice = np.eye(25).reshape(5, 5, 25)
    slopes = np.vstack([np.diff(lattice, axis=i).reshape(-1, 25) for i in (0, 1)])
    travel = np.linalg.solve(x.T @ x + .08 * slopes.T @ slopes, x.T @ y)
    # Named and audible evidence use the same scene tag vocabulary.
    policy = np.zeros((37, 23))
    labels = [*TAGS, *EVENTS[:3]]
    targets = np.eye(18)[[TAGS.index(label) for label in labels]]
    policy[9:27, :18] = 1.65 * targets[:18]
    # Snow can be a background detail in a scene with a different subject.
    ice = 9 + TAGS.index('ice')
    fit_sound_scenes(policy[ice:ice+1], "sound-scenes.csv", ["ice"])
    # Initialize each event from its corresponding catalog tag.
    policy[27:30, :18] = np.log1p(3.0) * targets[18:]
    fit_sound_scenes(policy[27:30], "sound-scenes.csv", EVENTS[:3])
    # One sustained, high-confidence recording should outweigh incidental
    # words from several packs. Weak scores are squared before pooling.
    policy[27:30] *= 3
    roles = policy[30:35]
    fit_sound_scenes(roles, "music-scenes.csv", ROLES)
    # Equal evidence for all roles supplies no preference for a setting.
    roles -= roles.mean(axis=0)
    # A section describes the whole passage. Give a clear contrast the
    # same influence as a sustained environmental recording.
    fit_sound_scenes(policy[35:], "section-scenes.csv", ["climax", "outro"])
    policy[35:] *= 3
    for i, (e, b) in enumerate(np.ndindex(3, 3)):
        policy[i, 18+e] = .36
        policy[i, 21:23] = [.22*(1-b/2), .22*b/2]
    # Fit the visual projection to pairs, anchored to the catalog for sparse
    # and missing labels. Never infer a general preference for a scene ID.
    rows = json.loads(preferences.read_text(encoding="utf-8-sig")) if preferences else []
    if rows:
        a = []
        for row in rows:
            delta = scene_vector(row["winner"]) - scene_vector(row["loser"])
            e, b = row["mood"]
            if not (0 <= e <= 1 and 0 <= b <= 1) or not delta.any():
                raise ValueError("Invalid scene pair.")
            a.append(np.outer(grid(e, b), delta).ravel())
        a = np.array(a)
        prior = policy[:9, :23].ravel()
        adjustment = np.linalg.solve(a @ a.T + 12*np.eye(len(a)), .15 - a @ prior)
        change = (a.T @ adjustment).reshape(9, 23)
        # Retain changes in taste across moods. Do not assign the average
        # preference from a small ballot to every unidentified song.
        neutral = np.mean([grid(*r["mood"]) for r in rows], axis=0)
        policy[:9] += change - neutral @ change
    print(f"{len(examples)} direction examples, {len(rows)} scene preferences")
    return policy.T, travel.T


def report(encoder, data):
    test = data["split"] == "test"
    pred = predict(encoder, data["x"][test]).argmax(axis=1)
    print("Held-out crops by weak label. Predicted columns", *EVENTS)
    for name in EVENTS:
        mask = data["y"][test] == name
        print(name, np.bincount(pred[mask], minlength=4), "sources",
              len(set(data["group"][test][mask])))


def train_sound(examples, manifest, mixes):
    feedback = examples["split"] == "feedback"
    base = examples
    if mixes is not None:
        if set(examples["group"][feedback]).intersection(examples["group"][~feedback]):
            raise ValueError("A feedback recording occurs on both sides of the split.")
        base = {k: a[~feedback] for k, a in examples.items()}
    encoder = fit_field_recordings(base, manifest) if manifest is not None else fit_encoder(base)
    if mixes is None:
        return encoder
    encoder = refine_field_mixes(encoder, examples, mixes)
    if feedback.any():
        return refine_events(encoder, examples["x"][feedback], examples["y"][feedback])
    return encoder


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("audio", type=Path)
    parser.add_argument("--preferences", type=Path)
    parser.add_argument("--roles", type=Path, required=True,
                        help="JSON object mapping training PCM digests to instrument roles")
    parser.add_argument("--field-sources", type=Path, help="Source manifest from wildlife.py")
    parser.add_argument("--field-mixes", type=Path, help="Additional four-rate field crops and mixes")
    parser.add_argument("--calls", type=Path, required=True,
                        help="Training WAV manifest for calls in mixed recordings")
    parser.add_argument("--ambience", type=Path, required=True,
                        help="Stereo nature training WAVs with sustained ambience")
    parser.add_argument("--corrections", type=Path)
    parser.add_argument("--examples", type=Path, default=HERE / "direction.csv")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if args.corrections and args.field_mixes:
        parser.error("Use augment_audio.py to prepare corrections at all four sample rates.")
    with np.load(args.audio, allow_pickle=False) as data:
        examples = add_corrections(data, args.corrections) if args.corrections else dict(data)
        manifest = json.loads(args.field_sources.read_text(encoding="utf-8-sig")) if args.field_sources else None
        mixes = None
        if args.field_mixes:
            with np.load(args.field_mixes, allow_pickle=False) as extra:
                mixes = dict(extra)
        encoder = train_sound(examples, manifest, mixes)
        roles = fit_roles(examples, json.loads(args.roles.read_text(encoding="utf-8-sig")))
        temporal = calls.train(examples, args.calls)
        stereo = ambience.train(examples, args.ambience)
        report(encoder, data)
    policy = fit_policy(args.examples, args.preferences)
    weights = np.concatenate([a.ravel() for a in (*encoder, *roles, *temporal, *stereo, *policy)]).astype("<f4")
    if not np.isfinite(weights).all():
        raise ValueError("Training produced nonfinite weights.")
    raw = weights.tobytes()
    args.output.write_bytes(raw)
    print(len(raw), "bytes", hashlib.sha256(raw).hexdigest())


if __name__ == "__main__":
    main()
