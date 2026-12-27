BEGIN { FS="," }
NR==1 { next }
{
    hits+=$47; restored+=$48; saved+=$49; created+=$50; bytes+=$51
    files+=$52; filebytes+=$53; expired+=$54; bypassed+=$55; evicted+=$56
    if($58+0>peak) peak=$58
    if($59+0>payload) payload=$59
    if($60+0>entries) entries=$60
    if($61+0>up) up=$61
    if($62+0>filetime) filetime=$62
    if($63+0>texture) texture=$63
    if($1<2000000) next
    if($21=="menu") { menus++; if ($9=="repeat") mr++; if ($15>33000) mg++ }
    if($20!="1x" || $21!="field") next
    field++
    if($15>gap) gap=$15
    if($11>0) skipped+=$11
    if($42>0) { shadows++; if($46==1) changed++; if($46!="") comparable++ }
    if($4==1) {
        if($35!="" && (!sample || $35+0<near)) {near=$35;sample=1}
        if($36+0>0) moved++
        if($22=="low_match") lost++
        if($9=="intermediate"){ nodes+=$40; matched+=$41 }
    }
}
END {
    printf "Runtime uploads across all recorded draws including warmup. %d active hits, %d restores (%.3f MiB saved), %d new (%.3f MiB).\n",hits,restored,saved/1048576,created,bytes/1048576
    printf "Reserve peaks %.3f MiB charged, %.3f MiB of texels, %d entries. %d expirations, %d bypasses, %d budget evictions.\n",peak/1048576,payload/1048576,entries,expired,bypassed,evicted
    printf "File textures created %d (%.3f MiB). Sampled total texture peak %.2f MiB. Worst runtime and file preparation %.3f and %.3f ms.\n",files,filebytes/1048576,texture/1048576,up/1000,filetime/1000
    printf "Menu after warmup. %d redraws, %d repeats, %d gaps above 33 ms.\n",menus,mr,mg
    printf "Normal-speed field after warmup. %d redraws, %d missed slots, largest app gap %.2f ms. %d low-match steps.\n",field,skipped,gap/1000,lost
    printf "Shadow geometry. %d changes in %d comparable draws, %d draws with shadows.\n",changed,comparable,shadows
    printf "On intermediate poses %d of %d model commands with nodes matched. %d single steps with player movement.\n",matched,nodes,moved
    if(sample) printf "Nearest display-enabled NPC during a single step, %d horizontal game units.\n",near
}
