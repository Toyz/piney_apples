BEGIN { FS="," }
NR>1 && $1+0 >= 2000 && $2+0>0 && $3!="" && $4!="" {
    elapsed+=$2
    main+=$2*$3
    process+=$2*$4
    if ($3>peak) peak=$3
    if ($5!="") {
        busy+=$5
        if ($5>gpu_peak) gpu_peak=$5
        n++
    }
}
END {
    if (!elapsed) { print "No CPU samples after warmup."; exit }
    printf "Main thread %.1f%% average, %.1f%% peak interval. Entire game process %.1f%% average. CPU 100%% = one logical CPU.\n",main/elapsed,peak,process/elapsed
    if (n) printf "AMD GPU busy %.1f%% sample average, %.1f%% sample peak (%d device-wide samples).\n",busy/n,gpu_peak,n
    else print "No AMD GPU counter available. A blank value means unknown."
}
NR>1 {
    if ($6+0>rss) rss=$6
    if ($8!="" && (!available || $8+0<available)) available=$8
    if ($9+0>vram) vram=$9
    if ($10+0>gtt) gtt=$10
}
END {
    if(rss) printf "Peak sampled process RSS %.1f MiB.\n",rss/1024
    if(available) printf "Minimum sampled system memory available %.1f MiB.\n",available/1024
    if(vram) printf "AMD device-wide VRAM peak %.1f MiB.\n",vram/1048576
    if(gtt) printf "AMD device-wide GTT peak %.1f MiB.\n",gtt/1048576
}
