# A speech service's answer (JSON) → start <tab> end <tab> word, from its top-level "words" list: ElevenLabs Scribe
# ({"text","start","end","type"}, only type "word" kept) or OpenAI ({"word","start","end"}). -v off=<seconds> adds the
# piece's start. Read with RS="," so no line is long (older awks copy the whole line for each character they look at).
# Run with LC_ALL=C: a \u escape becomes its UTF-8 bytes.
function hexval(h,    i, n) { n = 0; h = tolower(h); for (i = 1; i <= length(h); i++) n = n * 16 + index("0123456789abcdef", substr(h, i, 1)) - 1; return n }
function bytes(cp) {
  if (cp < 128) return sprintf("%c", cp)
  if (cp < 2048) return sprintf("%c%c", 192 + int(cp / 64), 128 + cp % 64)
  if (cp < 65536) return sprintf("%c%c%c", 224 + int(cp / 4096), 128 + int(cp / 64) % 64, 128 + cp % 64)
  return sprintf("%c%c%c%c", 240 + int(cp / 262144), 128 + int(cp / 4096) % 64, 128 + int(cp / 64) % 64, 128 + cp % 64)
}
function value(v) { if (d == 3 && ty[1] == "{" && pk[1] == "words" && ty[2] == "[" && ty[3] == "{") f[pk[3]] = v }
function emit(    w, t, s, e) {
  w = ("text" in f) ? f["text"] : f["word"]; t = ("type" in f) ? f["type"] : "word"
  if (t != "word" || !("start" in f) || !("end" in f) || f["start"] == "null" || f["end"] == "null") return
  gsub(/[\t\r\n]/, " ", w); gsub(/^ +/, "", w); gsub(/ +$/, "", w)
  if (w == "") return
  s = f["start"] + off; e = f["end"] + off; if (e < s + 0.05) e = s + 0.05
  printf "%.2f\t%.2f\t%s\n", s, e, w
}
BEGIN { RS = ","; d = 0; ins = 0; esc = 0; u = 0; hi = 0; bare = "" }
{
  line = (NR > 1 ? "," : "") $0; n = length(line)
  for (i = 1; i <= n; i++) {
    c = substr(line, i, 1)
    if (ins) {
      if (u) { hex = hex c; if (--u == 0) { cp = hexval(hex)
          if (cp >= 55296 && cp < 56320) hi = cp
          else { if (hi && cp >= 56320 && cp < 57344) cp = 65536 + (hi - 55296) * 1024 + (cp - 56320); hi = 0; cur = cur bytes(cp) } } }
      else if (esc) { esc = 0; if (c == "u") { u = 4; hex = "" } else if (c == "n" || c == "t" || c == "r") cur = cur " "; else if (c == "b" || c == "f") ; else cur = cur c }
      else if (c == "\\") esc = 1
      else if (c == "\"") { ins = 0; if (ty[d] == "{" && ek[d]) pk[d] = cur; else value(cur) }
      else cur = cur c
      continue
    }
    if (c ~ /[-+.0-9a-zA-Z]/) { bare = bare c; continue }
    if (bare != "") { value(bare); bare = "" }
    if (c == "\"") { ins = 1; cur = "" }
    else if (c == "{") { d++; ty[d] = "{"; ek[d] = 1; pk[d] = ""; if (d == 3) split("", f) }
    else if (c == "[") { d++; ty[d] = "["; ek[d] = 0 }
    else if (c == "}") { if (d == 3 && ty[1] == "{" && pk[1] == "words" && ty[2] == "[") emit(); d-- }
    else if (c == "]") d--
    else if (c == ":") ek[d] = 0
    else if (c == ",") { if (ty[d] == "{") ek[d] = 1 }
  }
}
