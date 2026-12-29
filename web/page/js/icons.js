// Icons are lines, drawn by Lucide like those of Onyx, with the ISC licence.

export const NS = "http://www.w3.org/2000/svg";

export function svg(name, attributes = {}) {
  const element = document.createElementNS(NS, name);
  for (const [key, value] of Object.entries(attributes)) element.setAttribute(key, value);
  return element;
}

/// An icon of these paths. It says nothing, so its button needs words.
export function icon(paths) {
  const picture = svg("svg", { viewBox: "0 0 24 24", "aria-hidden": "true", class: "icon" });
  picture.append(...paths.map((d) => svg("path", { d })));
  return picture;
}
