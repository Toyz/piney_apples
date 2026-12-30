# Keep the press that marks an issue separate from its preceding video timings.
# All data come from the finished trace. No file I/O during gameplay here.
BEGIN {
  FS=OFS=","
  print "marker","kind","mode","first_s","second_s","separation_ms","context","speed","preceding_1x_field_rows","preceding_max_finish_ms","preceding_missed_slots","preceding_low_match","preceding_skin_partial","preceding_shadow_rebuilt" > marks
}
NR==1 { print "marker,relative_ms," $0 > windows; next }
{
  r=NR-1
  line[r]=$0; t[r]=$1+0
  for (i=0;i<$73;i++) { tap[++n]=r; mode[n]=$74 }
  if ($20=="1x" && $21=="field" && $9=="intermediate") {
      mids++; recovered+=$75; missing+=$76; amb+=$77; bad+=$78; casts+=$79; rebuilt+=$80
      same+=$81; dups+=$82; reject+=$83; changed+=$84; unpaired+=$85; us+=$86
      if ($86+0>peak) peak=$86+0
      if ($84>0) moved++
      if ($41<$40) partial++
  }
}
END {
  # Match non-overlapping pairs by input edge. A toggle on/off pair also
  # qualifies, so callers must treat the labels as candidates.
  for(i=1;i<=n;i++){
    first=tap[i]; firstmode=mode[i]
    k="single"; second=""; delta=""
    if (i<n && mode[i+1]==firstmode && t[tap[i+1]]-t[first]<=1200000) {
      second=tap[++i]
      delta=sprintf("%.2f",(t[second]-t[first])/1000)
      second=sprintf("%.4f",t[second]/1000000)
      k="double"; pairs++
    }
    marker++
    # End BEFORE the first press. A redraw can still report 1x when
    # the fast-forward transition has already begun.
    start=first
    while (start>1 && t[first]-t[start-1]<=5000000) start--
    rows=late=lost=miss=rebuild=0; longest=""
    for(j=start;j<first;j++) {
      if(t[j]>=t[first]) continue
      print marker,sprintf("%.3f",(t[j]-t[first])/1000),line[j] > windows
      split(line[j],a,",")
      if(a[20]!="1x" || a[21]!="field" || a[22]=="fast")continue
      rows++; late+=a[11]
      if(a[15]!="" && (longest=="" || a[15]+0>longest)) longest=a[15]+0
      if(a[22]=="low_match")lost++
      if(a[9]=="intermediate" && a[41]+0<a[40]+0)miss++
      rebuild+=a[80]
    }
    split(line[first],a,",")
    print marker,k,firstmode,sprintf("%.4f",t[first]/1000000),second,delta,a[21],a[20],rows,(longest==""?"":sprintf("%.3f",longest/1000)),late,lost,miss,rebuild > marks
  }
  close(marks); close(windows)
  printf "Fast-forward presses %d. Candidate double taps %d, single presses %d. See markers.csv and before-taps.csv.\n",n,pairs,marker-pairs
  printf "Normal-speed field midpoints including warmup %d. Partial animated matches on %d. Draws recovered %d, missing %d, nonmutual %d, invalid %d.\n",mids,partial,recovered,missing,amb,bad
  printf "Paired shadow casts %d. Rebuilt %d, identical %d, missing or duplicate %d, rejected %d. Unpaired passes %d.\n",casts,rebuilt,same,dups,reject,unpaired
  printf "Geometry changed by rebuilding %d passes over %d midpoints. Mean shadow work per midpoint %.3f ms, peak %.3f ms.\n",changed,moved,(mids?us/mids/1000:0),peak/1000
}
