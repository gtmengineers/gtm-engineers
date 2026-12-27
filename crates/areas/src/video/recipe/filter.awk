# The picture-and-sound recipe for one clip: each kept piece cut out (a slight push-in on every other piece hides the
# jump), joined, cropped to the size around the speaker, captions burned in, loudness evened.
# In: start <tab> end <tab> zoom. Vars: W, H (finished size), CX (speaker, 0..1), subs (1 = burn ass), ass (file).
{ n++; s[n] = $1; e[n] = $2; z[n] = ($3 == "" ? 1 : $3) }
END {
  for (i = 1; i <= n; i++) {
    printf "[0:v]trim=start=%s:end=%s,setpts=PTS-STARTPTS,crop=w='min(iw,ih*%d/%d)':h='min(ih,iw*%d/%d)':x='max(0,min(iw-ow,iw*%s-ow/2))':y='(ih-oh)/2',scale=%d:%d", s[i], e[i], W, H, H, W, CX, W, H
    if (z[i] > 1) printf ",scale=%d:%d,crop=%d:%d:(iw-ow)/2:(ih-oh)*0.4", int(W * z[i] / 2) * 2, int(H * z[i] / 2) * 2, W, H
    printf ",setsar=1,fps=30,format=yuv420p[v%d];\n", i
    printf "[0:a]atrim=start=%s:end=%s,asetpts=PTS-STARTPTS,afade=t=in:d=0.02,afade=t=out:st=%.3f:d=0.03[a%d];\n", s[i], e[i], (e[i] - s[i] - 0.03 > 0 ? e[i] - s[i] - 0.03 : 0), i
  }
  for (i = 1; i <= n; i++) printf "[v%d][a%d]", i, i
  printf "concat=n=%d:v=1:a=1[vj][aj];\n", n
  if (subs == 1) printf "[vj]ass=%s[v];\n", ass; else printf "[vj]null[v];\n"
  printf "[aj]loudnorm=I=-16:TP=-1.5:LRA=11,aresample=48000[a]\n"
}
