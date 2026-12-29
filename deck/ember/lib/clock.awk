BEGIN {FS=","}
NR==1 || $1<2000000 {next}
{
    rate=$20
    counts[rate]++
    if ($15!="" && prev==rate) {
        if ($15>20000) over[rate]++
        if ($15>peak[rate]) peak[rate]=$15
    }
    prev=rate
    if ($19>0) {moved++; sum+=$19}
    if ($20=="1x" && $4==1) why[$22]++
    if ($20=="1x" && $21=="field" && $4==1) {
        if ($32>0) {
            turns++
            if ($9=="intermediate") midturn++
            else skipped[$22]++
        }
        if ($9=="intermediate" && $31>0) {arc++; objects+=$31}
    }
    if ($15>33000) {
        long++
        if (long<=12) printf "Gap at %.3f s, %.2f ms, %s, %s, %s. Step %.2f ms, matching %.2f ms, render %.2f ms, feedback %.2f ms, tick CPU %.2f ms.\n",$1/1e6,$15/1e3,$20,$21,$22,$23/1000,$24/1000,$25/1000,$26/1000,$27/1000
    }
}
END {
    for (r in counts) printf "%s, %d redraws. Within this speed, %d finish gaps over 20 ms, largest %.2f ms.\n", r,counts[r],over[r],peak[r]/1000
    printf "%d gaps above 33 ms across all speeds. %d snow midpoints, %d flake adjustments.\n",long,moved,sum
    printf "Normal-speed field steps with measured direction change %d, intermediate poses %d. Arc applied to %d model draws in %d poses.\n",turns,midturn,objects,arc
    for (reason in skipped) printf "Direction changes without a midpoint, %s %d\n",reason,skipped[reason]
    for (reason in why) printf "Single steps at normal speed, %s %d\n",reason,why[reason]
}
