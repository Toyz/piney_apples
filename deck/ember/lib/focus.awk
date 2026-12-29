# After exit only. Match overlapping three-second windows independently.
# Accept old Anchor traces too. Leave absent counters blank, never infer zero.
BEGIN {
    FS=OFS=","
    fields="circles ring_seen ring_paired ring_changed water_seen water_paired water_changed chest_casts chest_paired chest_rebuilt chat_slots_moved smoke_requests bubble_seen bubble_paired bubble_changed pickup_seen pickup_paired pickup_changed reflection_seen reflection_paired reflection_changed ambient_requests flare_requests spark_requests ambient_pairs ambient_patterns ambient_alpha smoke_seen smoke_paired smoke_changed cloud_seen cloud_paired cloud_changed mist_seen mist_paired mist_changed smoke_enter smoke_leave smoke_motion smoke_alpha cast_foe_seen cast_foe_ambiguous cast_foe_alpha cast_foe_unsafe cast_foe_static cast_foe_rebuilt cast_dying_seen cast_dying_ambiguous cast_dying_alpha cast_dying_unsafe cast_dying_static cast_dying_rebuilt cast_npc_seen cast_npc_ambiguous cast_npc_alpha cast_npc_unsafe cast_npc_static cast_npc_rebuilt cast_object_seen cast_object_ambiguous cast_object_alpha cast_object_unsafe cast_object_static cast_object_rebuilt cast_party_seen cast_party_ambiguous cast_party_alpha cast_party_unsafe cast_party_static cast_party_rebuilt cast_other_seen cast_other_ambiguous cast_other_alpha cast_other_unsafe cast_other_static cast_other_rebuilt"
    n=split(fields,name," ")
    gsub(/ /,",",fields)
    print "marker,kind,first_s,missed_5s,field_steps_3s,max_contact_drop,max_camera_turn_mdeg,max_player_step," fields
}
NR==FNR {
    if(FNR==1) next
    id[++total]=$1; kind[total]=$2; t[total]=$4; missed[total]=$11
    next
}
FNR==1 {
    for(i=1;i<=NF;i++) col[$i]=i
    next
}
{
    # The marker time is rounded to 100 microseconds by shadow.awk.
    now=sprintf("%.4f",$1)+0
    while(first<total && t[first+1]<=now) first++
    for(j=first+1;j<=total && t[j]-now<=3;j++) {
        steps[j]++
        if($(col["contact_drop"])+0>drop[j]+0)drop[j]=$(col["contact_drop"])
        if($(col["camera_turn_mdeg"])+0>turn[j]+0)turn[j]=$(col["camera_turn_mdeg"])
        if($(col["player_travel"])+0>move[j]+0)move[j]=$(col["player_travel"])
        for(i=1;i<=n;i++)if(name[i] in col)s[j,i]+=$(col[name[i]])
    }
}
END {
    for(j=1;j<=total;j++) {
        row=id[j] OFS kind[j] OFS t[j] OFS missed[j] OFS (steps[j]+0) OFS (drop[j]+0) OFS (turn[j]+0) OFS (move[j]+0)
        for(i=1;i<=n;i++)row=row OFS ((steps[j] && name[i] in col)?s[j,i]+0:"")
        print row
    }
}
