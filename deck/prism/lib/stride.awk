# Keep normal field steps only. Stats retain the ordinary rejection even
# if Stride replaced that command in an accepted intermediate picture.
BEGIN {
    FS=OFS=","
    print "time_s","decision","player_step","turn_deg","animated_draws","root_rejects","joint_rejects","model_id","node_index","reason","eligible","used","player_requests","player_spawned","other_spawned","shadow_us","finish_ms" > data
}
NR>1 && $4==1 && $20=="1x" && $21=="field" && $22!="fast" {
    used=($9=="intermediate" ? $104+0 : 0)
    print sprintf("%.6f",$1/1e6),$22,$36,$32/1000,$40,$98,$99,$100,$101,$102,$103,used,$105,$106,$107,$86,($15=="" ? "" : $15/1000) > data
    asks+=$105; made+=$106; other+=$107
    if ($9=="intermediate") {
        mids++; roots+=$98; joints+=$99; eligible+=$103; shown+=used
        if ($99>0 && $106>0) both++
        if ($99>0 && $106==0) separate++
    }
}
END {
    close(data)
    printf "Stride at 1x. %d intermediate poses, %d root rejections and %d animated draws with joint rejections. %d eligible held poses, %d used.\n",mids,roots,joints,eligible,shown
    printf "Running dust. Player requests %d, spawned %d, other spawns %d. Steps with a joint rejection and player dust %d, without player dust %d. See stride.csv.\n",asks,made,other,both,separate
}
