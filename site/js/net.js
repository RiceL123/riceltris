export class Net {
  constructor(app) {
    this.app = app;
    this.status = null;
  }

  frame() {}

  afterTick() {}

  page(el, box) {
    return [el("h1", {}, "lan"), box("rooms", el("p", { class: "muted", style: "margin:0" }, "Loading…"))];
  }
}
