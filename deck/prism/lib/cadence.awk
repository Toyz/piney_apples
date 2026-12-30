# App-side only. Preserve all normal-speed field rows after warmup,
# including late and repeated poses. Exclude menu, journal and 3x markers.
BEGIN {FS=","}
NR==1 {next}
$1>=2000000 && $20=="1x" && $21=="field" {
    n++;miss+=$11
    if($9=="intermediate") mid++
    if($9=="original") exact++
    if($9=="repeat"){repeats++;prior[last]++}
    if($15!=""){gaps++;if($15>20000)slow++;if($15>max)max=$15}
    if($16!=""){timed++;if($16>16683)over++}
    if($4==1 && $22!="fast") {
       single++
       if($22=="midpoint") made++
       if($32>0){turn++;if($22=="midpoint")arc++}
    }
}
{last=$22}
END {
    if(n==0){print "No normal-speed field samples after warmup.";exit}
    printf "Normal-speed field submissions after warmup %d. Originals %d, intermediate %d, repeat %d, other %d. Missed slots %d.\n",n,exact,mid,repeats,n-exact-mid-repeats,miss
    if(repeats)printf "Prior decision before repeats. New scene %d, journal %d, fast %d, previous-frame effect %d, low match %d, other %d.\n",prior["new_scene"],prior["journal"],prior["fast"],prior["feedback"],prior["low_match"],repeats-prior["new_scene"]-prior["journal"]-prior["fast"]-prior["feedback"]-prior["low_match"]
    if(single)printf "Single-step midpoints %d/%d (%.2f%%). Turning %d/%d.\n",made,single,100*made/single,arc,turn
    if(gaps)printf "Finish intervals over 20 ms %d/%d. Maximum %.3f ms.\n",slow,gaps,max/1000
    if(timed)printf "GPU canvas samples over 16.683 ms %d/%d.\n",over,timed
}
