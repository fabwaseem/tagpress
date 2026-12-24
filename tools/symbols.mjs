// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

// Build the symbol library from Tabler (MIT) and Lucide (ISC). Run once: node tools/symbols.mjs
import { readFileSync, writeFileSync } from "node:fs";
const nodes = JSON.parse(readFileSync("node_modules/@tabler/icons/tabler-nodes-outline.json", "utf8"));
const n = Number;
const shape = (t, a) => {
  if (t === "path") return a.d;
  if (t === "circle" || t === "ellipse") {
    const [x, y, rx, ry] = [n(a.cx), n(a.cy), n(a.rx ?? a.r), n(a.ry ?? a.r)];
    return `M${x - rx} ${y}A${rx} ${ry} 0 0 1 ${x + rx} ${y}A${rx} ${ry} 0 0 1 ${x - rx} ${y}Z`;
  }
  if (t === "rect") {
    const [x, y, w, h, r] = [n(a.x ?? 0), n(a.y ?? 0), n(a.width), n(a.height), n(a.rx ?? 0)];
    return r
      ? `M${x + r} ${y}H${x + w - r}A${r} ${r} 0 0 1 ${x + w} ${y + r}V${y + h - r}A${r} ${r} 0 0 1 ${x + w - r} ${y + h}H${x + r}A${r} ${r} 0 0 1 ${x} ${y + h - r}V${y + r}A${r} ${r} 0 0 1 ${x + r} ${y}Z`
      : `M${x} ${y}H${x + w}V${y + h}H${x}Z`;
  }
  if (t === "line") return `M${a.x1} ${a.y1}L${a.x2} ${a.y2}`;
  if (t === "polyline" || t === "polygon") return `M${a.points}${t === "polygon" ? "Z" : ""}`;
  throw new Error(t);
};
const tabler = (k) => {
  if (!nodes[k]) throw new Error(`no ${k}`);
  return nodes[k].filter(([, a]) => a.d !== "M0 0h24v24H0z").map(([t, a]) => shape(t, a));
};
const lucide = (k) => {
  const s = readFileSync(`node_modules/lucide-static/icons/${k}.svg`, "utf8");
  return [...s.slice(s.indexOf(">", s.indexOf("<svg")) + 1).matchAll(/<(\w+)([^>]*)\/>/g)].map((m) =>
    shape(m[1], Object.fromEntries([...m[2].matchAll(/([\w-]+)="([^"]*)"/g)].map((q) => [q[1], q[2]]))),
  );
};
const t = (id, name) => ({ id, name, d: tabler(id) });
const l = (id, name) => ({ id: `l-${id}`, name, d: lucide(id) });
const groups = {
  Allergens: [l("wheat", "Cereals with gluten"), l("shrimp", "Crustaceans"), l("egg", "Eggs"), l("fish", "Fish"), l("nut", "Nuts"), l("bean", "Soya"), l("milk", "Milk"), l("shell", "Molluscs"), l("sprout", "Mustard or celery"), l("wine", "Sulphites"), l("wheat-off", "Gluten free"), l("milk-off", "Dairy free"), l("nut-off", "Nut free"), l("egg-off", "Egg free"), l("vegan", "Vegan"), t("leaf", "Vegetarian")],
  "Food and storage": [t("snowflake", "Frozen"), t("temperature-minus", "Keep chilled"), t("temperature", "Temperature"), t("flame", "Hot"), t("pepper", "Spicy"), t("microwave", "Microwave"), t("clock", "Time"), t("calendar", "Date"), t("sun-off", "Keep out of sun"), t("bottle", "Bottle"), t("coffee", "Coffee"), t("honey" in nodes ? "honey" : "droplet", "Liquid"), t("salt", "Salt"), t("chef-hat", "Kitchen")],
  Washing: [t("wash", "Wash"), t("wash-temperature-1", "Wash at 30"), t("wash-temperature-2", "Wash at 40"), t("wash-temperature-3", "Wash at 50"), t("wash-temperature-4", "Wash at 60"), t("wash-gentle", "Gentle wash"), t("wash-hand", "Hand wash"), t("wash-off", "Do not wash"), t("bleach", "Bleach"), t("bleach-off", "Do not bleach"), t("wash-tumble-dry", "Tumble dry"), t("wash-tumble-off", "Do not tumble dry"), t("wash-dry-hang", "Line dry"), t("wash-dry-flat", "Dry flat"), t("ironing-1", "Cool iron"), t("ironing-2", "Warm iron"), t("ironing-3", "Hot iron"), t("ironing-off", "Do not iron"), t("wash-dryclean", "Dry clean"), t("wash-dryclean-off", "Do not dry clean"), t("hanger", "Hanger"), t("needle-thread", "Handmade")],
  Shipping: [l("wine", "Fragile"), t("arrow-big-up-lines", "This way up"), t("umbrella", "Keep dry"), t("package", "Parcel"), t("packages", "Parcels"), t("truck-delivery", "Delivery"), t("plane", "Air mail"), t("weight", "Heavy"), t("stack-2", "Stack"), t("hand-stop", "Handle with care"), t("scissors", "Cut here"), t("battery-2", "Battery")],
  Workshop: [t("alert-triangle", "Warning"), t("bolt", "Electricity"), t("biohazard", "Biohazard"), t("radioactive", "Radiation"), t("lock", "Locked"), t("tool", "Service"), t("plug", "Mains"), t("shield-check", "Checked"), t("helmet", "Head protection"), t("eyeglass", "Eye protection"), t("ban", "Forbidden"), t("info-circle", "Information")],
  Marks: [t("recycle", "Recycling"), t("ce", "CE"), t("trademark", "Trade mark"), t("registered", "Registered"), t("copyright", "Copyright"), t("award", "Award"), t("certificate", "Certified"), t("heart", "Heart"), t("star", "Star"), t("discount", "Discount"), t("tag", "Price tag"), t("paw", "Animals"), t("plant-2", "Plant"), t("flower", "Flower"), t("map-pin", "Place"), t("phone", "Phone"), t("mail", "Mail"), t("world", "Web"), t("check", "Tick"), t("x", "Cross")],
};
const seen = new Set();
const out = Object.entries(groups).map(([group, items]) => ({
  group,
  items: items.map((s) => {
    // The same drawing may sit in two groups under two names.
    const id = seen.has(s.id) ? `${s.id}-2` : s.id;
    seen.add(id);
    return { ...s, id };
  }),
}));
writeFileSync("src-tauri/resources/symbols.json", JSON.stringify(out));
console.log(out.map((g) => `${g.group} ${g.items.length}`).join(", "));
