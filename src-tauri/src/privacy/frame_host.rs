//! Which site a script registered for every document is running in.

/// A JavaScript expression for the host name of the document a script runs in, or `''` when it has
/// none that can be known.
///
/// `location.hostname` alone is not enough. It is empty in `about:blank`, `srcdoc` and `blob:`
/// frames, which belong to the page that made them. WebView2 was also seen running the scripts of a
/// frame with a same-origin address only on its first, blank document, whose window the real
/// document then keeps. In both cases the origin inherited from that page tells the site. A
/// sandboxed or `data:` document has an origin of its own, which names no site.
pub const FRAME_HOST: &str =
    "location.hostname||(()=>{try{return new URL(self.origin).hostname}catch(e){return''}})()";
