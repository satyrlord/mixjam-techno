"""PCM conversion and atomic WAV publication for the song tools."""
import os
from pathlib import Path
from tempfile import NamedTemporaryFile
import wave

import numpy as np


def unpack_pcm24(raw):
    """The signed integer samples (int32) of little-endian 24-bit PCM bytes."""
    b = np.frombuffer(raw, np.uint8).reshape(-1, 3).astype(np.int32)
    ints = b[:, 0] | (b[:, 1] << 8) | (b[:, 2] << 16)
    return np.where(ints >= 1 << 23, ints - (1 << 24), ints)


def signed_pcm(raw, width):
    """Keep the original integer precision for delivery trims."""
    if width == 3:
        return unpack_pcm24(raw)
    if width in (2, 4):
        return np.frombuffer(raw, '<i2' if width == 2 else '<i4')
    raise ValueError(f'The sample width {width} is not supported.')


def read_pcm(path):
    """Read the complete signed PCM recording as frames by channels."""
    try:
        with wave.open(str(path), 'rb') as audio:
            params = audio.getparams()
            raw = audio.readframes(params.nframes)
    except (wave.Error, EOFError) as error:
        raise ValueError(f'The WAV file {path} has an invalid audio format.') from error
    if params.nchannels < 1 or params.framerate < 1:
        raise ValueError(f'The WAV file {path} has an invalid audio format.')
    if len(raw) != params.nframes * params.nchannels * params.sampwidth:
        raise ValueError(f'The WAV file {path} is incomplete.')
    return params, signed_pcm(raw, params.sampwidth).reshape(-1, params.nchannels)


def read_wav(path):
    """Read 16-, 24-, or 32-bit PCM as a sample rate and normalized frames."""
    params, samples = read_pcm(path)
    return params.framerate, samples.astype(np.float32) / (1 << (8 * params.sampwidth - 1))


def write_pcm(path, channels, width, rate, raw):
    """Replace the destination only after a successful write. Preserve other hard links."""
    path = Path(path)
    with NamedTemporaryFile(dir=path.parent, suffix='.tmp', delete=False) as temporary:
        part = Path(temporary.name)
    try:
        with wave.open(str(part), 'wb') as audio:
            audio.setnchannels(channels)
            audio.setsampwidth(width)
            audio.setframerate(rate)
            audio.writeframes(raw)
        os.replace(part, path)
    finally:
        part.unlink(missing_ok=True)


def write_wav(path, rate, data):
    """Write float frames by channel as 16-bit PCM, limited to full scale."""
    ints = np.clip(np.round(np.asarray(data) * 32768), -32768, 32767).astype('<i2')
    write_pcm(path, ints.shape[1], 2, rate, ints.tobytes())
