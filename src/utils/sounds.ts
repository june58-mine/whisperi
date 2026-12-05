let audioCtx: AudioContext | null = null;
let resumePromise: Promise<AudioContext | null> | null = null;
let suspendTimer: ReturnType<typeof setTimeout> | null = null;

const IDLE_SUSPEND_MS = 5000;
const RESUME_TIMEOUT_MS = 500;

function clearSuspendTimer(): void {
  if (suspendTimer !== null) {
    clearTimeout(suspendTimer);
    suspendTimer = null;
  }
}

function scheduleIdleSuspend(delayMs = IDLE_SUSPEND_MS): void {
  clearSuspendTimer();
  suspendTimer = setTimeout(() => {
    suspendTimer = null;
    if (audioCtx && audioCtx.state === "running") {
      void audioCtx.suspend().catch(() => {});
    }
  }, delayMs);
}

function createAudioContext(): AudioContext | null {
  try {
    return new AudioContext();
  } catch {
    return null;
  }
}

async function resumeWithTimeout(ctx: AudioContext): Promise<boolean> {
  if (ctx.state === "running") return true;
  try {
    await Promise.race([
      ctx.resume(),
      new Promise<void>((_, reject) =>
        setTimeout(() => reject(new Error("AudioContext resume timed out")), RESUME_TIMEOUT_MS),
      ),
    ]);
    return (ctx.state as AudioContextState) === "running";
  } catch {
    return false;
  }
}

async function ensureRunningContext(): Promise<AudioContext | null> {
  clearSuspendTimer();
  if (resumePromise) return resumePromise;

  resumePromise = (async () => {
    if (!audioCtx || audioCtx.state === "closed") {
      audioCtx = createAudioContext();
    }
    if (!audioCtx) return null;

    if (audioCtx.state !== "running") {
      const ok = await resumeWithTimeout(audioCtx);
      if (!ok) {
        // Recreate if the existing context was bound to a stale/disconnected output device
        try {
          await audioCtx.close();
        } catch {
          // ignore
        }
        audioCtx = createAudioContext();
        if (!audioCtx) return null;
        const retried = await resumeWithTimeout(audioCtx);
        if (!retried) return null;
      }
    }

    return audioCtx;
  })();

  try {
    return await resumePromise;
  } finally {
    resumePromise = null;
  }
}

/**
 * Pre-warm the AudioContext while mic initialization is in flight so the
 * start tone plays immediately upon recording start, then auto-suspends when idle.
 */
export function warmupAudio(): void {
  void ensureRunningContext().then((ctx) => {
    if (ctx) scheduleIdleSuspend();
  });
}

async function playTone(
  startFreq: number,
  endFreq: number,
  duration: number,
): Promise<void> {
  try {
    const ctx = await ensureRunningContext();
    if (!ctx) return;

    const oscillator = ctx.createOscillator();
    const gain = ctx.createGain();

    oscillator.connect(gain);
    gain.connect(ctx.destination);

    // Small lookahead avoids clipping the attack immediately after resume()
    const startAt = ctx.currentTime + 0.01;
    const endAt = startAt + duration;

    oscillator.type = "sine";
    oscillator.frequency.setValueAtTime(startFreq, startAt);
    oscillator.frequency.linearRampToValueAtTime(endFreq, endAt);

    gain.gain.setValueAtTime(0.0001, startAt);
    gain.gain.linearRampToValueAtTime(0.3, startAt + 0.008);
    gain.gain.linearRampToValueAtTime(0, endAt);

    oscillator.onended = () => {
      oscillator.disconnect();
      gain.disconnect();
    };

    oscillator.start(startAt);
    oscillator.stop(endAt);

    scheduleIdleSuspend(Math.ceil((duration + 0.05) * 1000) + IDLE_SUSPEND_MS);
  } catch {
    // Audio not available, silently skip
  }
}

export function playStartSound(): Promise<void> {
  return playTone(600, 900, 0.15);
}

export function playStopSound(): Promise<void> {
  return playTone(900, 500, 0.2);
}

export function resetAudioForTests(): void {
  clearSuspendTimer();
  resumePromise = null;
  if (audioCtx) {
    void audioCtx.close().catch(() => {});
    audioCtx = null;
  }
}
