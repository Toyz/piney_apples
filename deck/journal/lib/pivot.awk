BEGIN {
    FS=","
    print "time_s,status,travel,turn_deg,follow_target_step,nearest_npc_xy,player_travel,strict_matches,retry_matches,model_draws,static_matches,retry_us,finish_gap_ms,pose" > events
}
NR>1 && $68!="" {
    print sprintf("%.4f",$1/1e6) "," $68 "," $33 "," sprintf("%.3f",$32/1000) "," $67 "," $35 "," $36 "," $69 "," $70 "," $17 "," $71 "," $72 "," ($15=="" ? "" : $15/1000) "," $9 > events
    if ($87==1) next
    totals[$68]++
    cases++
    if ($72!="") {
        tried++
        cost+=$72
        if($72+0>peak) peak=$72
    }
}
END {
    close(events)
    printf "Camera check including warmup. %d low-match decisions under the original rule. %d retries ran.\n",cases,tried
    printf "%d extra midpoints selected, %d qualifying midpoints withheld by Strict.\n",totals["shown"],totals["would_show"]
    if (tried) printf "Retry CPU-side elapsed time, mean %.3f ms, peak %.3f ms.\n",cost/tried/1000,peak/1000
    for (reason in totals) if(reason!="shown" && reason!="would_show") printf "Kept original fallback, %s %d\n",reason,totals[reason]
    if (!cases) print "No complete midpoint failures to retry this run. A close pass and a wall-side turn may exercise the test."
}
