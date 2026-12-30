# Only single steps, excluding fast-forward, stale zero-step draws and menus.
BEGIN{FS=OFS=","}
NR==1 {
 for(i=1;i<=NF;i++) c[$i]=i
 fields="area_kind player_travel camera_turn_mdeg camera_travel line_hit sphere_push final_radius display_radius return_applied player_dust_spawned paw_seen paw_paired paw_changed status_seen status_paired status_changed cursor_seen cursor_paired cursor_changed other_sprites spell_runs skill_starts anchor_ambiguous anchor_us mac_anu_object_mask skill_updates effect_draws circles ring_seen ring_paired ring_changed water_seen water_paired water_changed chest_casts chest_paired chest_rebuilt chat_live chat_slots_moved chat_max_shift acquire_us bubble_seen bubble_paired bubble_changed pickup_seen pickup_paired pickup_changed reflection_seen reflection_paired reflection_changed ambient_requests flare_requests spark_requests ambient_pairs ambient_patterns ambient_alpha smoke_seen smoke_paired smoke_changed cloud_seen cloud_paired cloud_changed mist_seen mist_paired mist_changed smoke_enter smoke_leave smoke_motion smoke_alpha smoke_active smoke_oldest smoke_max_life smoke_fading other_row_plus_one_1 other_row_plus_one_2 other_row_plus_one_3 other_row_plus_one_4 cast_foe_seen cast_foe_ambiguous cast_foe_alpha cast_foe_unsafe cast_foe_static cast_foe_rebuilt cast_dying_seen cast_dying_ambiguous cast_dying_alpha cast_dying_unsafe cast_dying_static cast_dying_rebuilt cast_npc_seen cast_npc_ambiguous cast_npc_alpha cast_npc_unsafe cast_npc_static cast_npc_rebuilt cast_object_seen cast_object_ambiguous cast_object_alpha cast_object_unsafe cast_object_static cast_object_rebuilt cast_party_seen cast_party_ambiguous cast_party_alpha cast_party_unsafe cast_party_static cast_party_rebuilt cast_other_seen cast_other_ambiguous cast_other_alpha cast_other_unsafe cast_other_static cast_other_rebuilt"
 size=split(fields,k," ")
 for(i=1;i<=size;i++) if(!(k[i] in c)){bad=1;exit 2}
 gsub(/ /,",",fields)
 print "time_s,decision," fields ",contact_drop,gpu_ms,finish_ms,missed" >data
 next
}
# Skill playback can run with the menu context. Never count a repeated draw.
$4==1 && $20=="1x" && $22!="fast" {
 starts+=$(c["skill_starts"]);calls+=$(c["skill_updates"]);attacks+=$(c["spell_runs"])
 if($21=="menu")menu+=$(c["skill_starts"])
}
$20!="1x" || $21!="field" || $22=="fast" || $4>1 {valid=0;next}
$4==1 && $108!="" {
 drop=""
 if(valid && area==$108 && $1-last<=50000 && $22=="midpoint" && ($89||$90) && $92>0 && radius>$92){
  drop=radius-$92
  if(drop>=350){jumps++;if(drop>biggest)biggest=drop}
 }
 valid=1;area=$108;radius=$92;last=$1
 row=sprintf("%.6f",$1/1e6) OFS $22
 for(i=1;i<=size;i++)row=row OFS $(c[k[i]])
 print row,drop,($16==""?"":$16/1000),($15==""?"":$15/1000),$11 >data
 for(i=138;i<=151;i++)sum[i]+=$i
 for(i=155;i<=NF;i++)sum[i]+=$i
 if($152!=""){town++;if(prior!="" && prior!=$152)changed++;prior=$152}else prior=""
}
END{
 if(bad)exit 2
 for(i=180;i<=186;i+=3) printf "%s seen %d, paired %d, changed %d.\n",(i==180?"Smoke":(i==183?"Cloud":"Mist")),sum[i],sum[i+1],sum[i+2]
 split("Foe Dying NPC Object Party Other",buckets," ")
 for(i=1;i<=6;i++){j=201+6*(i-1);printf "%s casts %d, ambiguous %d, alpha %d, unsafe %d, static %d, rebuilt %d.\n",buckets[i],sum[j],sum[j+1],sum[j+2],sum[j+3],sum[j+4],sum[j+5]}
 printf "Bubble groups seen %d, paired %d, moved %d. Pickup sparks seen %d, paired %d, changed %d. Reflection seen %d, paired %d, changed %d.\n",sum[165],sum[166],sum[167],sum[168],sum[169],sum[170],sum[171],sum[172],sum[173]
 printf "Ambient requests %d including flares %d and sparks %d. Stable pairs %d, pattern changes %d, transparency changes %d.\n",sum[174],sum[175],sum[176],sum[177],sum[178],sum[179]
 printf "Foot dust seen %d, paired %d, changed %d. Condition sprites seen %d, paired %d, changed %d.\n",sum[138],sum[139],sum[140],sum[141],sum[142],sum[143]
 printf "Overhead groups seen %d, paired %d, changed %d. All 1x single-step skill starts %d (menu %d), updates %d, attack systems run %d.\n",sum[144],sum[145],sum[146],starts,menu,calls,attacks
 printf "Portal draws %d. Spark sprites seen %d, paired %d, changed %d. Water draws seen %d, paired %d, changed %d. Chest casts %d, paired %d, rebuilt %d.\n",sum[155],sum[156],sum[157],sum[158],sum[159],sum[160],sum[161],sum[162],sum[163],sum[164]
 printf "Camera contact drops of 350 units or more %d, largest %.1f. Mac Anu object selections sampled %d, changed %d. See effects.csv.\n",jumps,biggest,town,changed
}
