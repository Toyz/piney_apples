# Application timings only. Ignore the first two seconds of startup.
BEGIN { FS="," }
NR==1 { next }
$1+0>=2000000 {
    if (!n) start=$1
    n++
    end=$1+$8
    steps+=$4
    if ($4>1) catchup++
    if ($6=="") failed++
    else {
        if ($9=="original") original++
        if ($9=="intermediate") { mid++; models+=$10; locked+=$12; if ($12>0) assisted++ }
        if ($9=="repeat") repeats++
        if ($9=="other") other++
    }
    if ($2!="") {
        dt=int(($2+5)/10)
        if (dt>50000) dt=50000
        bins[dt]++
        samples++
        if ($2+0>longest) longest=$2+0
    }
    if ($11>0) {
        late++
        outside+=$3
    }
    dropped+=$11
}
END {
    print "Piney Deck  |  " method "  |  FIFO  |  " mode "  |  " target " target  |  " scale "x  |  " poses "  |  original models"
    if (n<2 || end<=start) {
        print "Short recording. Please walk and pan for 30 seconds before quitting."
        exit
    }
    seconds=(end-start)/1000000
    printf "%.2f seconds after the two-second warmup, %d game steps (%.2f/s).\n",seconds,steps,steps/seconds
    printf "Submitted original poses %d, intermediate poses %d (%.2f/s combined).\n",original,mid,(original+mid)/seconds
    printf "Repeats %d, other redraws %d, surface misses %d.\n", repeats,other,failed
    printf "Missed presentation slots %d across %d late redraws. Redraws with multiple steps %d.\n", dropped,late,catchup
    printf "Skipped %.2f%% of the scheduled slots.\n",100*dropped/(dropped+n)
    if (late) printf "Mean gap between the preceding return and the late redraw starts %.2f ms.\n",outside/(1000*late)
    if (mid) printf "World-space matching confirmed %d static model draws over %d intermediate poses.\n", locked,assisted
    if (samples) {
        for (i=0; i<=50000; i++) {
            if (!(i in bins)) continue
            c+=bins[i]
            if (!lo && c>=samples*0.05) lo=i
            if (!med && c>=samples*0.50) med=i
            if (c>=samples*0.95) { hi=i; break }
        }
        printf "Redraw start interval in ms, p05 %.2f, median %.2f, p95 %.2f, max %.2f.\n",lo/100,med/100,hi/100,longest/1000
    }
    if (mid>0) printf "Averaged %.1f model draw commands updated per intermediate pose.\n",models/mid
    if (poses=="exact") print "Original poses only. Repeats are expected in this comparison."
    else if (target==60 && !mid) print "No intermediate poses recorded. Try walking and turning the camera in open space."
    print "These are app submissions. Repeated or dropped pictures on the display need a separate display trace."
}
