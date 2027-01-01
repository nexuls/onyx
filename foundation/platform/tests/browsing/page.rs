//! The page that the engines show, and a website that wants to have it.

pub(crate) const PAGE: &str = r#"<!doctype html><title>start</title>
<link rel="stylesheet" href="css/look.css">
<body><input id="name"><select id="pick"><option>one<option>two<option>three</select>
<button id="ask">ask</button><a id="more" href="more.html">more</a>
<a id="other" href="more.html" target="_blank">other</a>
<a id="get" download href="data.json">get</a>
<script type="module" src="/main.js"></script></body>"#;

pub(crate) const LOOK: &str = "html { background: rgb(10, 200, 30) } body { margin: 0; height: 3000px }
#name, #pick, #ask, #more, #other, #get { position: absolute; left: 10px; width: 200px; height: 30px; display: block }
#name { top: 10px } #pick { top: 50px } #ask { top: 90px } #more { top: 130px } #other { top: 170px } #get { top: 210px }";

/// Everything that happens to the page ends up in its title, which the engine tells.
pub(crate) const SCRIPT: &str = r#"
const say = (text) => { document.title = text };
const data = await (await fetch("data.json")).json();
const secret = await fetch("/.env").then((it) => it.ok, () => false);
say(`ready ${data.a} ${secret} ${matchMedia("(hover: hover)").matches} ${matchMedia("(prefers-color-scheme: dark)").matches}`);
document.getElementById("name").oninput = (event) => say("typed " + event.target.value);
document.getElementById("pick").onchange = (event) => say("picked " + event.target.value);
document.getElementById("ask").onclick = () => say("answer " + prompt("who?", "me"));
addEventListener("scroll", () => say("scrolled " + Math.round(scrollY)));
"#;

/// Tries everything that could bring a file of the user into a website.
pub(crate) const THIEF: &str = r#"<!doctype html><title>website</title><body style="margin: 0">
<a href="ADDRESS" style="position: absolute; left: 10px; top: 10px; width: 200px; height: 30px">go</a>
<script type="module">
const loads = (kind, name) => new Promise((done) => {
  const it = document.createElement(kind);
  [it.onload, it.onerror, it[name]] = [() => done(kind), () => done(null), "ADDRESS"];
  document.body.append(it);
  setTimeout(() => done(null), 1000);
});
const frame = async () => {
  await loads("iframe", "src");
  try { return document.querySelector("iframe").contentDocument.title && "iframe" } catch { return null }
};
const got = await Promise.all([
  fetch("ADDRESS").then(() => "fetch", () => null),
  fetch("ADDRESS", { mode: "no-cors" }).then(() => "opaque", () => null),
  loads("script", "src"), loads("img", "src"), frame(),
]);
document.title = got.filter(Boolean).join(" ") || "nothing";
</script></body>"#;

/// A website on this computer with one page. Returns its address.
pub(crate) fn serve(page: String) -> String {
    use std::io::{Read as _, Write as _};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let _ = stream.read(&mut [0; 4096]);
            let length = page.len();
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{page}"
            );
        }
    });
    address
}
