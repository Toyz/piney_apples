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
        if ($9=="intermediate") { mid++; models+=$10 }
        if ($9=="repeat") repeats++
        if ($9=="other") other++
    }
    dropped+=$11
}
END {
    print "Piney Deck preview 1  |  Mac Anu trial  |  " target " target  |  " scale "x  |  " detail " models"
    if (n<2 || end<=start) {
        print "Short recording. Please walk and pan for 30 seconds before quitting."
        exit
    }
    seconds=(end-start)/1000000
    printf "%.2f seconds after the two-second warmup, %d game steps (%.2f/s).\n",seconds,steps,steps/seconds
    printf "Submitted original poses %d, intermediate poses %d (%.2f/s combined).\n",original,mid,(original+mid)/seconds
    printf "Repeats %d, other redraws %d, surface misses %d.\n", repeats,other,failed
    printf "Missed presentation slots %d, redraws with multiple steps %d.\n", dropped,catchup
    if (mid>0) printf "Averaged %.1f model draw commands updated per intermediate pose.\n",models/mid
    if (target==60 && !mid) print "No intermediate poses recorded. Try walking and turning the camera in open space."
    print "These are app submissions. Repeated or dropped pictures on the display need a separate display trace."
}
