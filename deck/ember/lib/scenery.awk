# Columns 1 through 86 retain the Shadow layout. The last simulation step
# owns the probe, so use single normal-speed steps for the diagnostic tables.
BEGIN {
    FS=OFS=","
    print "time_s","camera_calls","line_hit","sphere_push","correction_units","final_radius","travel","turn_deg","target_step","partial_retry","decision","status","original_matches","candidate_matches","static_matches","total","finish_ms" > turns
    print "time_s","active_lights","draw_calls","again_calls","first_pattern","first_alpha4096","decision" > lamps
}
NR>1 && $4==1 && $20=="1x" && $21=="field" && $22!="fast" {
    t=sprintf("%.6f",$1/1e6)
    if ($88 || $87 || $32>=4000) {
        print t,$88,$89,$90,$91,$92,$33,$32/1000,$67,$87,$22,$68,$69,$70,$71,$17,($15=="" ? "" : $15/1000) > turns
        if ($32>=4000) spikes++
        if ($89 || $90) contact++
    }
    if ($87) {
        attempts++
        if ($68=="shown" || $68=="would_show") {
            if ($68=="shown") shown++
            else possible++
            gain+=($70-$69)
        }
    }
    if ($94 || $95) {
        print t,$93,$94,$95,$96,$97,$22 > lamps
        if ($93>0) { draw+=$94; again+=$95 }
        if ($97!="") valid++
    }
}
END {
    close(lamps)
    close(turns)
    printf "At 1x on single field steps, %d partial retries, %d selected, %d qualifying control samples withheld. Total additional matches in qualifying candidates %d.\n",attempts,shown,possible,gain
    printf "Camera contact on %d steps, turns of at least 4 degrees on %d. See turns.csv.\n",contact,spikes
    printf "With active room lights, %d Draw calls and %d Again calls. First-light intensity sampled on %d steps. See lights.csv.\n",draw,again,valid
}
