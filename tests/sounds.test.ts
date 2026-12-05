import { describe, expect, test, beforeEach, afterEach } from "bun:test";
import { playStartSound, playStopSound, resetAudioForTests } from "@/utils/sounds";

class FakeAudioParam {
  setValueAtTime() {}
  linearRampToValueAtTime() {}
}

class FakeOscillatorNode {
  type = "sine";
  frequency = new FakeAudioParam();
  onended: (() => void) | null = null;
  startedAt: number | null = null;
  stoppedAt: number | null = null;
  connect() {}
  disconnect() {}
  start(when = 0) {
    this.startedAt = when;
  }
  stop(when = 0) {
    this.stoppedAt = when;
  }
}

class FakeGainNode {
  gain = new FakeAudioParam();
  connect() {}
  disconnect() {}
}

describe("sounds", () => {
  const originalAudioContext = globalThis.AudioContext;

  beforeEach(() => {
    resetAudioForTests();
  });

  afterEach(() => {
    resetAudioForTests();
    globalThis.AudioContext = originalAudioContext;
  });

  test("resumes a suspended AudioContext before starting oscillator", async () => {
    const events: string[] = [];
    let resumeCalls = 0;

    class SuspendedAudioContext {
      state: AudioContextState = "suspended";
      currentTime = 0;
      destination = {};
      async resume() {
        resumeCalls += 1;
        events.push("resume:start");
        await Promise.resolve();
        this.state = "running";
        this.currentTime = 0.05;
        events.push("resume:done");
      }
      async suspend() {
        this.state = "suspended";
      }
      async close() {
        this.state = "closed";
      }
      createOscillator() {
        const osc = new FakeOscillatorNode();
        const origStart = osc.start.bind(osc);
        osc.start = (when = 0) => {
          events.push(`start:${this.state}:${when.toFixed(2)}`);
          origStart(when);
        };
        return osc;
      }
      createGain() {
        return new FakeGainNode();
      }
    }

    globalThis.AudioContext = SuspendedAudioContext as unknown as typeof AudioContext;

    await playStartSound();
    expect(resumeCalls).toBe(1);
    expect(events).toEqual(["resume:start", "resume:done", "start:running:0.06"]);

    await playStopSound();
    expect(resumeCalls).toBe(1);
    expect(events[3]).toBe("start:running:0.06");
  });

  test("recreates AudioContext if resume fails on a stale context", async () => {
    let instances = 0;
    let startedCount = 0;

    class FlakyFirstAudioContext {
      state: AudioContextState = "suspended";
      currentTime = 0;
      destination = {};
      private readonly id: number;
      constructor() {
        instances += 1;
        this.id = instances;
      }
      async resume() {
        if (this.id === 1) {
          throw new Error("stale device");
        }
        this.state = "running";
      }
      async suspend() {
        this.state = "suspended";
      }
      async close() {
        this.state = "closed";
      }
      createOscillator() {
        const osc = new FakeOscillatorNode();
        osc.start = () => {
          startedCount += 1;
        };
        return osc;
      }
      createGain() {
        return new FakeGainNode();
      }
    }

    globalThis.AudioContext = FlakyFirstAudioContext as unknown as typeof AudioContext;

    await playStartSound();
    expect(instances).toBe(2);
    expect(startedCount).toBe(1);
  });
});
