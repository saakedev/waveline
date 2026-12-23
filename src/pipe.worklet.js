// Turns pieces of sound that arrive now and then into sound that flows. They come from the app (src/desk.ts) and only
// go to the picture, so a gap is filled with silence at once instead of waiting for what is late.
registerProcessor('pipe', class extends AudioWorkletProcessor {
  constructor() {
    super();
    this.pieces = [];
    this.at = 0;
    this.stored = 0;
    this.flows = false;
    this.port.onmessage = ({ data }) => { this.pieces.push(data); this.stored += data.length / 2; };
  }

  process(inputs, [output]) {
    const [left, right] = output;
    // Enough to bridge the time between two pieces, and never so much that the picture falls behind the music.
    const lead = sampleRate * .02;
    if (!this.flows && this.stored >= lead) this.flows = true;
    while (this.stored > lead * 5) this.skip(this.stored - lead);
    if (!this.flows) return true;
    for (let i = 0; i < left.length; i++) {
      const piece = this.pieces[0];
      if (!piece) { this.flows = false; break; }
      left[i] = piece[this.at];
      right[i] = piece[this.at + 1];
      this.at += 2;
      this.stored--;
      if (this.at >= piece.length) { this.pieces.shift(); this.at = 0; }
    }
    return true;
  }

  skip(frames) {
    while (frames > 0 && this.pieces.length) {
      const here = Math.min(Math.ceil(frames), (this.pieces[0].length - this.at) / 2);
      this.at += here * 2;
      this.stored -= here;
      frames -= here;
      if (this.at >= this.pieces[0].length) { this.pieces.shift(); this.at = 0; }
    }
  }
});
