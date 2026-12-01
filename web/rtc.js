/*
 * window.riceltrisRtc: one WebRTC data channel for LAN play, with no servers (iceServers: []).
 *   host() -> Promise<offer SDP>       accept(answer SDP) -> Promise<bool>
 *   join(offer SDP) -> Promise<answer SDP>
 *   send(text) -> bool                 poll() -> next received text or null (unless onmessage is set)
 *   close()                            state: "idle" | "connecting" | "open" | "closed"
 *   localSdp: SDP once gathering is complete ("" before)    error: why it closed
 *   onmessage(text), onstatechange(state): optional callbacks
 * Failed calls resolve to "" / false and set state "closed" with error.
 */
window.riceltrisRtc = (() => {
  const api = { state: "idle", error: "", localSdp: "", onmessage: null, onstatechange: null };
  let pc = null;
  let dc = null;
  let inbox = [];

  const setState = (state, error) => {
    if (error && !api.error) api.error = error;
    if (api.state === state) return;
    api.state = state;
    if (api.onstatechange) api.onstatechange(state);
  };

  const fail = (e) => {
    setState("closed", String((e && e.message) || e));
  };

  const fresh = () => {
    api.close();
    inbox = [];
    api.error = "";
    api.localSdp = "";
    const conn = new RTCPeerConnection({ iceServers: [] });
    const channel = conn.createDataChannel("riceltris", { negotiated: true, id: 0, ordered: true });
    channel.onopen = () => {
      if (pc === conn) setState("open");
    };
    channel.onclose = () => {
      if (pc === conn) setState("closed", "the connection was closed");
    };
    channel.onmessage = (e) => {
      const text = typeof e.data === "string" ? e.data : new TextDecoder().decode(e.data);
      if (api.onmessage) api.onmessage(text);
      else inbox.push(text);
    };
    conn.onconnectionstatechange = () => {
      if (pc === conn && conn.connectionState === "failed" && api.state === "open") {
        setState("closed", "lost the connection to the other player");
      }
    };
    pc = conn;
    dc = channel;
    setState("connecting");
    return conn;
  };

  const gathered = (conn) =>
    new Promise((resolve) => {
      if (conn.iceGatheringState === "complete") return resolve();
      conn.addEventListener("icegatheringstatechange", () => {
        if (conn.iceGatheringState === "complete") resolve();
      });
    });

  const describe = async (conn, desc) => {
    await conn.setLocalDescription(desc);
    await gathered(conn);
    if (pc !== conn) return "";
    api.localSdp = conn.localDescription.sdp;
    return api.localSdp;
  };

  api.host = async () => {
    try {
      const conn = fresh();
      return await describe(conn, await conn.createOffer());
    } catch (e) {
      fail(e);
      return "";
    }
  };

  api.join = async (offer) => {
    try {
      const conn = fresh();
      await conn.setRemoteDescription({ type: "offer", sdp: offer });
      return await describe(conn, await conn.createAnswer());
    } catch (e) {
      fail(e);
      return "";
    }
  };

  api.accept = async (answer) => {
    try {
      await pc.setRemoteDescription({ type: "answer", sdp: answer });
      return true;
    } catch (e) {
      fail(e);
      return false;
    }
  };

  api.send = (text) => {
    if (!dc || dc.readyState !== "open") return false;
    dc.send(text);
    return true;
  };

  api.poll = () => (inbox.length ? inbox.shift() : null);

  api.close = () => {
    if (pc) pc.close();
    pc = null;
    dc = null;
    if (api.state !== "idle") setState("closed", "the connection was closed");
  };

  return api;
})();
