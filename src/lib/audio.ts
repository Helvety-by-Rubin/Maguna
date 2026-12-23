const SAMPLE_RATE = 16_000;
const MAX_CLIP_SECONDS = 30;
const MIN_CLIP_SECONDS = 20;
const SILENCE_PEAK = 0.004;

/** Decodes a recording to 16 kHz mono, which is what the speech model expects. */
export async function decodeRecording(file: File): Promise<Float32Array> {
  const context = new OfflineAudioContext(1, 1, SAMPLE_RATE);
  const audio = await context.decodeAudioData(await file.arrayBuffer()).catch(() => {
    throw new Error("This audio format is not supported.");
  });
  const mono = new Float32Array(audio.length);
  for (let c = 0; c < audio.numberOfChannels; c++) {
    const channel = audio.getChannelData(c);
    for (let i = 0; i < mono.length; i++) mono[i] += channel[i] / audio.numberOfChannels;
  }
  return mono;
}

/** Cuts long audio at its quietest points, so words are not split. Silent clips are dropped. */
export function splitAtPauses(samples: Float32Array): Float32Array[] {
  const clips: Float32Array[] = [];
  const windowSize = SAMPLE_RATE / 5;
  let start = 0;
  while (start < samples.length) {
    let end = samples.length;
    if (end - start > MAX_CLIP_SECONDS * SAMPLE_RATE) {
      let quietest = Infinity;
      const last = start + MAX_CLIP_SECONDS * SAMPLE_RATE - windowSize;
      for (let at = start + MIN_CLIP_SECONDS * SAMPLE_RATE; at <= last; at += windowSize / 2) {
        let energy = 0;
        for (let i = at; i < at + windowSize; i++) energy += samples[i] * samples[i];
        if (energy < quietest) {
          quietest = energy;
          end = at + windowSize / 2;
        }
      }
    }
    const clip = samples.subarray(start, end);
    if (clip.some((s) => Math.abs(s) > SILENCE_PEAK)) clips.push(clip);
    start = end;
  }
  return clips;
}

/** Wraps samples in a 16-bit PCM WAV file. */
export function encodeWav(samples: Float32Array): Uint8Array {
  const bytes = new Uint8Array(44 + samples.length * 2);
  const view = new DataView(bytes.buffer);
  const text = (offset: number, value: string) => {
    for (let i = 0; i < value.length; i++) bytes[offset + i] = value.charCodeAt(i);
  };
  text(0, "RIFF");
  view.setUint32(4, bytes.length - 8, true);
  text(8, "WAVEfmt ");
  view.setUint32(16, 16, true);
  view.setUint16(20, 1, true);
  view.setUint16(22, 1, true);
  view.setUint32(24, SAMPLE_RATE, true);
  view.setUint32(28, SAMPLE_RATE * 2, true);
  view.setUint16(32, 2, true);
  view.setUint16(34, 16, true);
  text(36, "data");
  view.setUint32(40, samples.length * 2, true);
  for (let i = 0; i < samples.length; i++) {
    const s = Math.max(-1, Math.min(1, samples[i]));
    view.setInt16(44 + i * 2, Math.round(s * 32767), true);
  }
  return bytes;
}
