function createAudio(getPlayerFinishRank) {
  return {
    ctx: null,
    muted: false,
    unlocked: false,
    master: null,
    engOsc1: null,
    engOsc2: null,
    engFilter: null,
    engGain: null,
    screechGain: null,
    screechFilter: null,
    noiseBuf: null,
    lastCrashAt: 0,

    init: function () {
      if (this.unlocked) {
        if (this.ctx && this.ctx.state === "suspended") {
          try {
            this.ctx.resume();
          } catch (e) {}
        }
        return;
      }
      try {
        const AC = window.AudioContext || window.webkitAudioContext;
        if (!AC) return;
        const ac = new AC();
        this.ctx = ac;
        if (ac.state === "suspended") ac.resume();
        const master = ac.createGain();
        master.gain.value = this.muted ? 0.0 : 0.3;
        master.connect(ac.destination);
        this.master = master;

        const engFilter = ac.createBiquadFilter();
        engFilter.type = "lowpass";
        engFilter.frequency.value = 320;
        engFilter.Q.value = 2.2;

        const engGain = ac.createGain();
        engGain.gain.value = 0.14;

        const osc1 = ac.createOscillator();
        osc1.type = "sawtooth";
        osc1.frequency.value = 58;

        const osc2 = ac.createOscillator();
        osc2.type = "triangle";
        osc2.frequency.value = 29;

        osc1.connect(engFilter);
        osc2.connect(engFilter);
        engFilter.connect(engGain);
        engGain.connect(master);
        osc1.start();
        osc2.start();
        this.engOsc1 = osc1;
        this.engOsc2 = osc2;
        this.engFilter = engFilter;
        this.engGain = engGain;

        const bufLen = Math.floor(ac.sampleRate * 1.5);
        const noiseBuf = ac.createBuffer(1, bufLen, ac.sampleRate);
        const data = noiseBuf.getChannelData(0);
        for (let i = 0; i < bufLen; i++) {
          data[i] = Math.random() * 2 - 1;
        }
        this.noiseBuf = noiseBuf;

        const screechSrc = ac.createBufferSource();
        screechSrc.buffer = noiseBuf;
        screechSrc.loop = true;

        const screechFilter = ac.createBiquadFilter();
        screechFilter.type = "bandpass";
        screechFilter.frequency.value = 1350;
        screechFilter.Q.value = 7.0;

        const screechGain = ac.createGain();
        screechGain.gain.value = 0.0;

        screechSrc.connect(screechFilter);
        screechFilter.connect(screechGain);
        screechGain.connect(master);
        screechSrc.start();
        this.screechFilter = screechFilter;
        this.screechGain = screechGain;
        this.unlocked = true;
      } catch (e) {}
    },

    toggleMute: function () {
      this.muted = !this.muted;
      if (!this.master || !this.ctx) return;
      try {
        this.master.gain.setTargetAtTime(
          this.muted ? 0.0 : 0.3,
          this.ctx.currentTime,
          0.03,
        );
      } catch (e) {
        this.master.gain.value = this.muted ? 0.0 : 0.3;
      }
    },

    updateEngine: function (speedNorm, throttleOn, slipNorm) {
      if (!this.unlocked || !this.ctx) return;
      try {
        const t = this.ctx.currentTime;
        const load = throttleOn ? 1.0 : 0.35;
        const baseFreq = 52 + speedNorm * 145 + (throttleOn ? 12 : 0);
        this.engOsc1.frequency.setTargetAtTime(baseFreq, t, 0.04);
        this.engOsc2.frequency.setTargetAtTime(baseFreq * 0.5, t, 0.04);
        this.engFilter.frequency.setTargetAtTime(
          240 + speedNorm * 620 + load * 190,
          t,
          0.05,
        );
        this.engGain.gain.setTargetAtTime(
          0.11 + load * 0.11 + speedNorm * 0.06,
          t,
          0.05,
        );
        const screech = clamp(slipNorm, 0, 1);
        this.screechGain.gain.setTargetAtTime(screech * 0.22, t, 0.035);
        this.screechFilter.frequency.setTargetAtTime(
          1150 + screech * 520,
          t,
          0.04,
        );
      } catch (e) {}
    },

    silenceEngine: function () {
      if (!this.unlocked || !this.ctx) return;
      try {
        const t = this.ctx.currentTime;
        this.engGain.gain.setTargetAtTime(0.0, t, 0.06);
        this.screechGain.gain.setTargetAtTime(0.0, t, 0.04);
      } catch (e) {}
    },

    playCrash: function (intensity) {
      if (!this.unlocked || !this.ctx || this.muted) return;
      const nowMs = performance.now();
      if (nowMs - this.lastCrashAt < 95) return;
      this.lastCrashAt = nowMs;
      try {
        const ac = this.ctx;
        const t = ac.currentTime;
        const vol = clamp(intensity, 0.15, 1.0);
        const osc = ac.createOscillator();
        const g = ac.createGain();
        osc.type = "triangle";
        osc.frequency.setValueAtTime(145, t);
        osc.frequency.exponentialRampToValueAtTime(36, t + 0.17);
        g.gain.setValueAtTime(0.45 * vol, t);
        g.gain.exponentialRampToValueAtTime(0.001, t + 0.18);
        osc.connect(g);
        g.connect(this.master);
        osc.start(t);
        osc.stop(t + 0.19);
        if (this.noiseBuf) {
          const ns = ac.createBufferSource();
          ns.buffer = this.noiseBuf;
          const nf = ac.createBiquadFilter();
          nf.type = "lowpass";
          nf.frequency.value = 680;
          const ng = ac.createGain();
          ng.gain.setValueAtTime(0.28 * vol, t);
          ng.gain.exponentialRampToValueAtTime(0.001, t + 0.11);
          ns.connect(nf);
          nf.connect(ng);
          ng.connect(this.master);
          ns.start(t);
          ns.stop(t + 0.12);
        }
      } catch (e) {}
    },

    playTone: function (freq, dur, type, delay, gainVal) {
      if (!this.unlocked || !this.ctx || this.muted) return;
      try {
        const ac = this.ctx;
        const t = ac.currentTime + (delay || 0);
        const osc = ac.createOscillator();
        const g = ac.createGain();
        osc.type = type || "triangle";
        osc.frequency.setValueAtTime(freq, t);
        g.gain.setValueAtTime(gainVal || 0.22, t);
        g.gain.exponentialRampToValueAtTime(0.001, t + dur);
        osc.connect(g);
        g.connect(this.master);
        osc.start(t);
        osc.stop(t + dur + 0.01);
      } catch (e) {}
    },

    playCountdownBeep: function (isGo) {
      if (isGo) {
        this.playTone(880, 0.3, "triangle", 0, 0.26);
        this.playTone(1318.5, 0.34, "sine", 0.02, 0.2);
      } else {
        this.playTone(440, 0.15, "triangle", 0, 0.22);
      }
    },

    playLapChime: function (isFinish) {
      if (isFinish) {
        Weekend.podium(this, getPlayerFinishRank());
      } else {
        this.playTone(587.33, 0.14, "triangle", 0.0, 0.22);
        this.playTone(880.0, 0.26, "triangle", 0.11, 0.24);
      }
    },
  };
}
