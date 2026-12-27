# The speech tool's answer (one JSON line per piece of sound: "tokens" and "timestamps") → words with their times.
# First file: the pieces (name, where its sound starts, where its own words start). Second: the JSON lines, in the same order. Out: start <tab> end <tab> word.
function strings(line, key, out,    i, c, n, cur, ins, esc, p) {
  p = index(line, "\"" key "\"")
  if (!p) return 0
  i = p + length(key) + 2
  while (substr(line, i, 1) != "[" && i <= length(line)) i++
  n = 0; ins = 0; esc = 0; cur = ""
  for (i++; i <= length(line); i++) {
    c = substr(line, i, 1)
    if (ins) {
      if (esc) { cur = cur c; esc = 0 }
      else if (c == "\\") esc = 1
      else if (c == "\"") { out[++n] = cur; cur = ""; ins = 0 }
      else cur = cur c
    } else if (c == "\"") ins = 1
    else if (c == "]") break
  }
  return n
}
function numbers(line, key, out,    p, q, s) {
  p = index(line, "\"" key "\"")
  if (!p) return 0
  s = substr(line, p); p = index(s, "["); q = index(s, "]")
  return split(substr(s, p + 1, q - p - 1), out, /, */)
}
function flush() { if (w != "") { e = (we > ws ? we : ws + 0.1); if (ws >= keep - 0.02) printf "%.2f\t%.2f\t%s\n", ws, e, w; w = "" } }
FNR == NR { split($0, f, ","); off[NR] = f[2] + 0; from[NR] = f[3] + 0; next }
{
  k++; keep = from[k]; nt = strings($0, "tokens", tok); numbers($0, "timestamps", ts); nd = numbers($0, "durations", du)
  for (i = 1; i <= nt; i++) {
    t = tok[i]; at = ts[i] + off[k]; d = (nd >= i ? du[i] + 0 : 0.08)
    if (substr(t, 1, 1) == " ") { flush(); t = substr(t, 2); ws = at }
    else if (w == "") ws = at
    w = w t; we = at + (d > 0.4 ? 0.4 : d)
  }
  flush()
}
