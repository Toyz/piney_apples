# Column names keep this report independent of the historical CSV offsets.
# Associate GPU times with the latest 1x game step in the same gameplay run.
BEGIN { FS=OFS="," }
NR==1{
    for(i=1;i<=NF;i++) col[$i]=i
    if(!("glows_applied" in col)){bad=1; exit 2}
    fields="area_kind player_travel camera_turn_mdeg camera_travel line_hit sphere_push line_poly sphere_poly sphere_offset final_radius desired_distance display_radius target_travel view_dot cleared_contact return_applied nearest_npc_xy npc_slots_moved npc_max_step chat_live chat_slots_moved chat_max_shift player_dust_requests player_dust_spawned smoke_requests joint_rejected_draws stride_applied shadow_rebuilt shadow_rejected glows_visible glows_matched glows_alpha glows_motion glows_applied"
    n=split(fields,keys," ")
    gsub(/ /,",",fields)
    print "time_s,pose," fields ",gpu_ms,finish_ms,missed,marker_presses" >data
    next
}
$20!="1x" || $21!="field" || $22=="fast" || $4>1 {valid=0;next}
$4==1 {
    valid=($108!="")
    if(!valid)next
    values=""
    for (i=1;i<=n;i++) values=values OFS $(col[keys[i]])
    town=($108==0);closeup=(town && $92>0 && $92<=340)
    if(town){contacts+=($89||$90); clears+=$121; adjustments+=$119}
    chat+=$130>0; shifts+=$131; moving+=$128>0; smoke+=$127
    visible+=$133; matched+=$134; alpha+=$135; moved+=$136; used+=$137
    active=$1
}
valid && $1-active<50000 {
    if($16!="" && town){
        timed++;over+=($16>16680)
        if(closeup){near++;slow+=($16>16680)}
    }
    print sprintf("%.6f",$1/1e6),$9 values,($16==""?"":$16/1000),($15==""?"":$15/1000),$11,$73 >data
}
END{
    if(bad)exit 2
    close(data)
    printf "Town camera. %d contact steps, %d clearances and %d adjusted steps.\n",contacts,clears,adjustments
    printf "Town GPU. %d of %d draws over 16.68 ms. At radius 340 or closer, %d of %d.\n",over,timed,slow,near
    printf "Motion. %d steps with moving NPC slots, %d steps with active chat slots, %d chat shifts, %d smoke requests.\n",moving,chat,shifts,smoke
    printf "Dungeon glow packets on eligible pairs. %d visible, %d matched, %d alpha changes, %d moves, %d adjusted.\n",visible,matched,alpha,moved,used
}
