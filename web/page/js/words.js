// What the page says.

export const out = {
  refused: ["The speaker did not let you in", "You can ask again if that was a mistake."],
  removed: ["The speaker has ended your visit", "You can ask to join again."],
  full: ["The presentation is full", "There is room again when somebody leaves."],
  closed: ["Nobody else can join", "The speaker has closed the door. Ask them to open it."],
  over: ["The presentation is over", "You can close this page."],
  left: ["You have left", "The speaker has to let you in again if you come back."],
  version: ["This page does not fit the speaker’s Onyx", "Reload the page. If that does not help, the speaker’s Onyx needs an update."],
};

export const outcome = {
  not_drawn: "The slide was changed, but it cannot be drawn.",
  late: "The slide had just changed, so nothing was done.",
  not_yours: "You have no control any more.",
  no_such_slide: "There is no such slide any more.",
};

/// The speaker in the list, where everybody has to see who that is.
export function speaker(name = "Host") {
  return name === "Host" ? name : `${name} (host)`;
}

/// What a guest did last.
export function deed({ who, action }) {
  if (typeof action === "object") return `${who} went to slide ${action.go_to + 1}`;
  const did = {
    next: "went to the next slide",
    back: "went back",
    first: "went to the first slide",
    last: "went to the last slide",
    black: "made the screen black",
    white: "made the screen white",
    slide: "showed the slide again",
  };
  return `${who} ${did[action] ?? "did something"}`;
}

/// How good the connection is, in a few words.
export function connection(way, quality) {
  if (way === "none") return "Not connected";
  const ways = { direct: "direct", meeting: "through the meeting point" };
  if (!quality) return `Measuring the connection, ${ways[way]}`;
  const { grade, latency, percent } = quality;
  const lost = percent ? `, ${percent} % lost` : "";
  return `${grade[0].toUpperCase()}${grade.slice(1)} connection, ${milliseconds(latency)}, ${ways[way]}${lost}`;
}

const milliseconds = (it) => (it < 1 ? "under 1 ms" : `${Math.round(it)} ms`);

function speed(bytes) {
  const whole = Math.round(bytes);
  if (whole < 1000) return `${whole} ${whole === 1 ? "byte" : "bytes"} per second`;
  if (bytes < 1e6) return `${(bytes / 1000).toFixed(1)} KB per second`;
  return `${(bytes / 1e6).toFixed(1)} MB per second`;
}

/// All numbers with their names.
export function numbers(quality, delay, loaded, count) {
  const none = "Not measured yet";
  const loss = quality?.loss;
  const without = quality?.way === "meeting" ? "Not measured this way" : none;
  return [
    ["Latency", quality ? `${milliseconds(quality.latency)}, varies by ${milliseconds(quality.jitter)}` : none],
    ["Slide change", delay === null ? "None by you yet" : milliseconds(delay)],
    ["Lost", loss ? `${loss.lost} of ${loss.of} answers` : without],
    ["Arrives", quality ? speed(quality.down) : none],
    ["Sent", quality ? speed(quality.up) : none],
    ["Slides loaded", `${loaded} of ${count}`],
  ];
}

export function clock(milliseconds) {
  const all = Math.max(0, Math.floor(milliseconds / 1000));
  const two = (it) => String(it).padStart(2, "0");
  const [hours, minutes] = [Math.floor(all / 3600), Math.floor(all / 60) % 60];
  return hours ? `${hours}:${two(minutes)}:${two(all % 60)}` : `${minutes}:${two(all % 60)}`;
}
