# Preserve eligible menu ticks as well as field ticks. Categories stay separate.
BEGIN{FS=OFS=","}
NR==1{
 for(i=1;i<=NF;i++) col[$i]=i
 fields="context decision pose finish_interval_us missed_slots ff_presses area_kind chat_live bubble_seen bubble_paired bubble_changed fading ambient_requests aim_seen aim_paired aim_changed attack_seen attack_paired attack_changed health_seen health_paired health_changed broken_seen broken_paired broken_changed protect_seen protect_paired protect_changed chat_expired chat_unlisted chat_no_point chat_layout chat_window chat_label lens_seen lens_paired lens_changed gate_seen gate_paired gate_material gate_changed field_pairs field_alpha field_uv field_changed"
 n=split(fields,key," ")
 for(i=1;i<=n;i++)if(!(key[i] in col)){bad=1;exit 2}
 gsub(/ /,",",fields)
 print "time_s," fields > data
 next
}
$4==1 && $20=="1x" && ($21=="field" || $21=="menu") && $22!="fast" {
 row=sprintf("%.6f",$1/1e6)
 for(i=1;i<=n;i++){x=$(col[key[i]]);row=row OFS x;sum[key[i]]+=x}
 print row >data
}
END{
 if(bad)exit 2
 split("aim attack health broken protect lens gate",groups," ")
 for(i=1;i<=7;i++){g=groups[i];printf "%s seen %d, paired %d, changed %d.\n",g,sum[g"_seen"],sum[g"_paired"],sum[g"_changed"]}
 printf "Chat expired %d, unlisted %d, missing projection %d, layout %d, complete window %d, label %d.\n",sum["chat_expired"],sum["chat_unlisted"],sum["chat_no_point"],sum["chat_layout"],sum["chat_window"],sum["chat_label"]
 printf "Field pairs %d, small alpha changes %d, UV changes %d, modified %d.\n",sum["field_pairs"],sum["field_alpha"],sum["field_uv"],sum["field_changed"]
}
