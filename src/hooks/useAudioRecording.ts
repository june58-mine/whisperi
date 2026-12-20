import { useState, useCallback, useRef, useEffect } from "react";
import {
  startRecording as apiStartRecording,
  stopRecording as apiStopRecording,
  pasteText,
  onAudioLevel,
  onRecordingError,
  getSetting,
  setSetting,
  saveTranscription,
  onSettingsChanged,
} from "@/services/tauriApi";
import { playStartSound, playStopSound, warmupAudio } from "@/utils/sounds";
import {
  classifyStartFailure,
  surfaceMicWarning,
  clearMicWarning,
} from "@/utils/micWarning";
import {
  loadTranscriptionSettings,
  buildTranscriptionDictionary,
  transcribe,
  enhance,
  formatOutput,
} from "./useTranscriptionPipeline";
import { applyAlwaysDictionaryCorrections } from "@/models/dictionary";

/** The backend owns prompt-echo suppression; preserve non-empty dictionary terms
 * because they may be exactly what the user spoke. */
function isEmptyTranscription(text: string): boolean {
  return !text.trim();
}

function withTimeout<T>(promise: Promise<T>, ms: number, label: string): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error(`${label} timed out after ${ms / 1000}s`)), ms);
    promise.then(
      (val) => { clearTimeout(timer); resolve(val); },
      (err) => { clearTimeout(timer); reject(err); },
    );
  });
}

type RecordingPhase = "idle" | "recording" | "processing";

interface UseAudioRecordingOptions {
  onToast?: (props: {
    title: string;
    description: string;
    variant: "default" | "destructive" | "success";
  }) => void;
}

export function useAudioRecording({ onToast }: UseAudioRecordingOptions = {}) {
  const [phase, setPhase] = useState<RecordingPhase>("idle");
  const phaseRef = useRef<RecordingPhase>("idle");
  const [audioLevel, setAudioLevel] = useState(0);
  const [transcript, setTranscript] = useState("");
  const unlistenRef = useRef<(() => void)[]>([]);
  const recordingStartRef = useRef<number | null>(null);
  const startInFlightRef = useRef(false);
  const pendingStopRef = useRef(false);
  const pendingCancelRef = useRef(false);
  const soundEnabledRef = useRef(true);
  // Synchronous re-entrancy guard for stop(): the `phase` check alone is
  // stale under two rapid hotkey-release events (React commits state async),
  // which let one recording transcribe and paste twice.
  const stopInFlightRef = useRef(false);

  const setPhaseSync = useCallback((next: RecordingPhase) => {
    phaseRef.current = next;
    setPhase(next);
  }, []);

  // Cache soundEnabled so start/stop tones fire without an extra IPC roundtrip
  useEffect(() => {
    let cancelled = false;
    const syncSoundSetting = () => {
      getSetting<boolean>("soundEnabled")
        .then((val) => {
          if (!cancelled) soundEnabledRef.current = val !== false;
        })
        .catch(() => {});
    };
    syncSoundSetting();
    const unlistenP = onSettingsChanged(syncSoundSetting);
    return () => {
      cancelled = true;
      void unlistenP.then((fn) => fn());
    };
  }, []);

  // Subscribe to audio-level and recording-error events
  useEffect(() => {
    let cancelled = false;

    async function subscribe() {
      const unlistenLevel = await onAudioLevel((level) => {
        if (!cancelled) setAudioLevel(level);
      });
      const unlistenError = await onRecordingError((error) => {
        if (!cancelled) {
          pendingStopRef.current = false;
          pendingCancelRef.current = false;
          setPhaseSync("idle");
          onToast?.({
            title: "Recording Error",
            description: error,
            variant: "destructive",
          });
        }
      });
      if (!cancelled) {
        unlistenRef.current = [unlistenLevel, unlistenError];
      } else {
        unlistenLevel();
        unlistenError();
      }
    }

    subscribe();
    return () => {
      cancelled = true;
      unlistenRef.current.forEach((fn) => fn());
      unlistenRef.current = [];
    };
  }, [onToast, setPhaseSync]);

  const runStop = useCallback(async () => {
    if (phaseRef.current !== "recording" || stopInFlightRef.current) return;
    stopInFlightRef.current = true;
    setPhaseSync("processing");
    // Capture duration as soon as we know the user released the hotkey,
    // before any awaits that would inflate the recorded length.
    const durationMs =
      recordingStartRef.current !== null
        ? Math.round(performance.now() - recordingStartRef.current)
        : null;
    recordingStartRef.current = null;

    try {
      if (soundEnabledRef.current) void playStopSound();

      const audioData = await withTimeout(apiStopRecording(), 10_000, "stopRecording");
      setAudioLevel(0);

      const settings = await loadTranscriptionSettings();
      const transcriptionDict = buildTranscriptionDictionary(
        settings.dictionary,
        settings.agentName,
        settings.agentAliases,
      );

      const transcribeTimeoutMs = Math.max(
        125_000,
        Math.ceil(audioData.length / (20 * 1024 * 1024)) * 125_000,
      );
      const { text: providerText, detectedLanguage } = await withTimeout(
        transcribe(audioData, settings, transcriptionDict),
        transcribeTimeoutMs,
        "transcribe",
      );
      console.log("[Whisperi] Transcription:", providerText);
      if (detectedLanguage) {
        console.log("[Whisperi] Detected language:", detectedLanguage);
      }

      if (isEmptyTranscription(providerText)) {
        console.log(
          "[Whisperi] Empty transcription, skipping.",
        );
        return;
      }

      const correctedText = applyAlwaysDictionaryCorrections(
        providerText,
        settings.dictionary,
      );
      let finalText = correctedText;
      let rawAiResponse: string | null = null;
      // A failed enhancement falls back to the raw transcript, which looks
      // identical to "cleanup had nothing to do" in English but drops all
      // punctuation in Chinese. Record the reason so the failure is
      // recoverable from history instead of console-only.
      let enhancementError: string | null = null;
      try {
        const result = await withTimeout(
          enhance(correctedText, settings, detectedLanguage),
          45_000,
          "enhance",
        );
        finalText = result.finalText;
        rawAiResponse = result.rawAiResponse;
        void setSetting("reasoningLastError", "").catch(() => {});
      } catch (e) {
        console.error("[Whisperi] Enhancement error:", e);
        enhancementError = String(e);
        // Persisted so the AI Models panel can show it in the other window.
        void setSetting("reasoningLastError", enhancementError).catch(() => {});
        if (settings.debugMode) {
          finalText = `${correctedText}\n\n[Enhancement Error]\n${e}`;
        }
      }

      const outputText = formatOutput(
        providerText,
        finalText,
        rawAiResponse,
        !!settings.debugMode,
      );
      setTranscript(outputText);

      if (settings.autoPaste !== false) {
        await withTimeout(pasteText(outputText), 10_000, "pasteText");
      }

      await saveTranscription(
        providerText,
        finalText !== providerText ? finalText : null,
        rawAiResponse !== null
          ? "ai"
          : finalText !== providerText
            ? "dictionary"
            : "none",
        settings.agentName,
        enhancementError,
        durationMs,
      );
    } catch (e) {
      // Backend gate for silent/too-short clips (AudioError::NoSpeech) — an
      // accidental tap or silence hold must reset quietly, not raise a toast.
      if (String(e).includes("No speech detected")) {
        console.log("[Whisperi] No speech detected, skipping.");
        setAudioLevel(0);
        return;
      }
      console.error("[Whisperi] Transcription failed:", e);
      onToast?.({
        title: "Transcription Failed",
        description: String(e),
        variant: "destructive",
      });
    } finally {
      stopInFlightRef.current = false;
      setPhaseSync("idle");
    }
  }, [onToast, setPhaseSync]);

  const start = useCallback(
    async (deviceId?: string) => {
      if (phaseRef.current !== "idle" || startInFlightRef.current || stopInFlightRef.current) {
        return;
      }
      startInFlightRef.current = true;
      pendingStopRef.current = false;
      pendingCancelRef.current = false;
      // Capture before the await so the duration reflects "user pressed
      // hotkey" rather than "Rust finished initializing cpal". The ~50–100ms
      // device-startup overhead is acceptable per the spec; cleared on failure
      // so a failed start doesn't poison the next recording.
      recordingStartRef.current = performance.now();
      if (soundEnabledRef.current) warmupAudio();
      try {
        await apiStartRecording(deviceId);
        startInFlightRef.current = false;

        if (pendingCancelRef.current) {
          pendingCancelRef.current = false;
          pendingStopRef.current = false;
          recordingStartRef.current = null;
          await apiStopRecording().catch(() => {});
          setAudioLevel(0);
          setPhaseSync("idle");
          return;
        }

        setPhaseSync("recording");
        void clearMicWarning();

        if (pendingStopRef.current) {
          pendingStopRef.current = false;
          void runStop();
          return;
        }

        if (soundEnabledRef.current) void playStartSound();
      } catch (e) {
        startInFlightRef.current = false;
        pendingStopRef.current = false;
        pendingCancelRef.current = false;
        recordingStartRef.current = null;
        setPhaseSync("idle");
        const warning = await classifyStartFailure(deviceId);
        if (warning) {
          await surfaceMicWarning(warning);
        } else {
          onToast?.({
            title: "Failed to start recording",
            description: String(e),
            variant: "destructive",
          });
        }
      }
    },
    [onToast, runStop, setPhaseSync],
  );

  const stop = useCallback(async () => {
    if (startInFlightRef.current) {
      pendingStopRef.current = true;
      return;
    }
    await runStop();
  }, [runStop]);

  const toggle = useCallback(
    async (deviceId?: string) => {
      if (phaseRef.current === "idle") {
        await start(deviceId);
      } else if (phaseRef.current === "recording") {
        await stop();
      }
      // If processing, ignore toggle
    },
    [start, stop],
  );

  const cancel = useCallback(async () => {
    if (startInFlightRef.current) {
      pendingCancelRef.current = true;
      pendingStopRef.current = false;
      return;
    }
    if (phaseRef.current === "recording" || phaseRef.current === "processing") {
      try {
        await apiStopRecording();
      } catch {
        // ignore
      }
      recordingStartRef.current = null;
      setAudioLevel(0);
      setPhaseSync("idle");
    }
  }, [setPhaseSync]);

  return {
    phase,
    isRecording: phase === "recording",
    isProcessing: phase === "processing",
    audioLevel,
    transcript,
    start,
    stop,
    toggle,
    cancel,
  };
}
