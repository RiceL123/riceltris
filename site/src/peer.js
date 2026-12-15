const GATHER_TIMEOUT_MS = 4000;

export class Peer {
  constructor() {
    this.pc = new RTCPeerConnection({ iceServers: [] });
    this.dc = this.pc.createDataChannel("riceltris", { negotiated: true, id: 0, ordered: true });
    this.state = "connecting";
    this.error = "";
    this.inbox = [];
    this.outbox = [];
    this.opened = false;
    this.dc.onopen = () => {
      this.opened = true;
      this.state = "open";
      for (const text of this.outbox) this.dc.send(text);
      this.outbox = [];
    };
    this.dc.onclose = () => this.close("the connection was closed");
    this.dc.onmessage = (e) => this.inbox.push(String(e.data));
    this.lite = false;
    this.pc.onconnectionstatechange = () => {
      if (this.pc.connectionState !== "failed") return;
      if (this.opened) this.close("the connection failed");
      else if (this.lite) this.close("could not reach the host; check the network and the code");
    };
  }

  gathered() {
    if (this.pc.iceGatheringState === "complete") return Promise.resolve();
    return new Promise((resolve) => {
      const done = () => { if (this.pc.iceGatheringState === "complete") resolve(); };
      this.pc.addEventListener("icegatheringstatechange", done);
      setTimeout(resolve, GATHER_TIMEOUT_MS);
    });
  }

  async offer() {
    await this.pc.setLocalDescription(await this.pc.createOffer());
    await this.gathered();
    return this.pc.localDescription.sdp;
  }

  async answer(offerSdp) {
    await this.pc.setRemoteDescription({ type: "offer", sdp: offerSdp });
    await this.pc.setLocalDescription(await this.pc.createAnswer());
    await this.gathered();
    return this.pc.localDescription.sdp;
  }

  async joinRoom(offerSdp) {
    this.lite = true;
    await this.pc.setRemoteDescription({ type: "offer", sdp: offerSdp });
    await this.pc.setLocalDescription(await this.pc.createAnswer());
  }

  async accept(answerSdp) {
    await this.pc.setRemoteDescription({ type: "answer", sdp: answerSdp });
  }

  send(text) {
    if (this.dc.readyState === "open") this.dc.send(text);
    else if (this.state !== "closed") this.outbox.push(text);
  }

  take() {
    const out = this.inbox;
    this.inbox = [];
    return out;
  }

  close(reason = "closed") {
    if (this.state === "closed") return;
    this.state = "closed";
    this.error = reason;
    try { this.dc.close(); } catch {}
    try { this.pc.close(); } catch {}
  }
}
