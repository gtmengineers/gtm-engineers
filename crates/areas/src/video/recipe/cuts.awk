# Where to split a long recording's sound for the speech tool: at a pause, every 15–35 seconds (30 when nobody pauses).
# In: ffmpeg silencedetect lines. Out: one line "t1,t2,…" (empty when the recording is short).
/silence_start/ { for (i = 1; i <= NF; i++) if ($i == "silence_start:") s = $(i + 1) }
/silence_end/ { for (i = 1; i <= NF; i++) if ($i == "silence_end:") { mid[++n] = (s + $(i + 1)) / 2 } }
END {
  last = 0; out = ""
  while (dur - last > 40) {
    best = last + 30; d = 1e9
    for (i = 1; i <= n; i++) if (mid[i] > last + 15 && mid[i] <= last + 35) { x = mid[i] - (last + 30); if (x < 0) x = -x; if (x < d) { d = x; best = mid[i] } }
    out = out (out == "" ? "" : ",") sprintf("%.3f", best); last = best
  }
  print out
}
