# Median and p95 in 0.01 ms bins. Omit repeats and unsuccessful surfaces
# from the measurements for the two directions of motion.
BEGIN { FS="," }
function add(k,us,    bin) {
    bin=int((us+5)/10)
    if (bin>50000) bin=50000
    hist[k,bin]++
    count[k]++
}
function quant(k,q,   i,n) {
    for (i=0;i<=50000;i++) {
        if (!((k,i) in hist)) continue
        n+=hist[k,i]
        if (n>=q*count[k]) return i/100
    }
    return 0
}
NR>1 && $1+0>=2000000 {
    if (prior && $6!="" && $15!="") {
        if (prev=="original" && $9=="intermediate") add("mid",$15)
        if (prev=="intermediate" && $9=="original") add("base",$15)
    }
    if ($16!="") {
        add("gpu",$16)
        if ($16+0>16683.351) slow_gpu++
    }
    if ($17+0>peak) peak=$17+0
    if ($13+0>0) { waited++; dur+=$13 }
    prev=$9
    prior=($6!="")
}
END {
    if (count["mid"] && count["base"]) {
        printf "Median app finish gaps, original to intermediate %.2f ms and intermediate to original %.2f ms. Target 16.68 ms each.\n",quant("mid",0.50),quant("base",0.50)
    }
    if (waited) printf "Held %d present requests, %.2f ms average wait after submission.\n",waited,dur/(1000*waited)
    if (peak) printf "Peak model draw commands per frame %d. One model may use several commands.\n",peak
    if (count["gpu"]) {
        printf "GPU canvas time, median %.2f ms, p95 %.2f ms. %d of %d timed draws exceeded 16.68 ms.\n",quant("gpu",0.50),quant("gpu",0.95),slow_gpu,count["gpu"]
        print "Canvas time excludes prior uploads and presentation. CPU and GPU work may overlap."
    } else print "No usable GPU timestamps. Empty GPU durations mean unavailable or no draw."
}
