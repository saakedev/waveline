// Decides how sharp the stage is drawn: one step down when frames run long, back up when they do not.
// A phone that saves power shows 30 frames a second however little there is to draw, and a softer
// picture does not change that. So a step that brought nothing is taken back, and that pace is normal.
export function createPace(steps, { long = 24 } = {}) {
  let step = 0;
  let slow = 0;
  let average = 0;
  let frames = 0;
  let changedAt = -Infinity;
  let raisedAt = -Infinity;
  // How long it waits before it tries to be sharper. A try that fails makes the next one wait longer, but it never
  // gives up: one busy minute must not leave the picture soft for the rest of the evening.
  let patience = 12000;
  const failed = () => { patience = Math.min(Math.max(60000, patience * 2), 480000); };
  // What the frames took before the last step down, and the pace that turned out to be a limit.
  let before = 0;
  let limit = 0;

  function change(by, now) {
    step += by;
    slow = 0;
    frames = 0;
    changedAt = now;
    if (by < 0) raisedAt = now;
    return true;
  }

  return {
    get step() { return step; },
    // Takes the time of a frame and how long it took. Returns whether the step changed.
    push(now, elapsed) {
      if (elapsed > 400) return false;
      frames++;
      average = frames > 1 ? average * .95 + elapsed * .05 : elapsed;
      slow = slow * .95 + (elapsed > Math.max(long, limit * 1.3) ? .05 : 0);
      if (before) {
        // Give the last step a moment to show what it brought.
        if (frames < 40) return false;
        const helped = average < before * .88;
        const was = before;
        before = 0;
        if (!helped && average < 45) {
          limit = was;
          failed();
          return change(-1, now);
        }
      }
      if (slow > .6 && step < steps - 1) {
        // Back down so soon after going up: stay there for a good while.
        if (now - raisedAt < 6000) failed();
        before = average;
        return change(1, now);
      }
      if (slow < .02 && step && now - changedAt > patience) return change(-1, now);
      return false;
    },
  };
}
