# Compact view for spreadsheet users. Split at context and speed boundaries.
BEGIN {
  FS=OFS=","
  print "start_s","context","speed","redraws","steps","midpoints","repeats","missed_slots","max_gap_ms","max_step_ms","max_render_ms","max_canvas_ms","low_match","camera_over_350","nearest_npc_xy","player_travel","node_draws_unmatched_on_midpoints","shadow_comparisons","shadow_changes","reserve_hits","reserve_saved_bytes","runtime_new_bytes","file_new_bytes","snow_midpoints","pivot_shown","pivot_would_show","max_retry_us,ff_presses,skin_recovered,missing_skinned_draws,shadow_casts,shadow_rebuilt,shadow_changed_passes,max_shadow_us"
}
function flush() {
  if (!n) return
  print sprintf("%.3f",first/1e6),ctx,rate,n,steps,mid,rep,miss,ms(gap),ms(step),ms(render),ms(gpu),low,large,near,move,nodes,comp,changes,hits,saved,created,files,snow,shown,would,extra,presses,skin,misskin,casts,rebuilt,passes,peak
}
function ms(x) {return x=="" ? "" : sprintf("%.3f",x/1000)}
NR==1 {next}
{
  bucket=int($1/1e6)
  if (!n || sec!=bucket || $20!=rate || $21!=ctx) {
    flush()
    first=$1; sec=bucket; rate=$20; ctx=$21
    n=steps=mid=rep=miss=low=large=nodes=comp=changes=hits=saved=created=files=snow=shown=would=extra=presses=skin=misskin=casts=rebuilt=passes=peak=0
    near=gap=step=render=gpu=move=""
  }
  n++
  if ($68=="shown") shown++
  if ($68=="would_show") would++
  if ($72+0>extra) extra=$72
  presses+=$73; skin+=$75; misskin+=$76+$77+$78; casts+=$79; rebuilt+=$80; passes+=$84
  if ($86+0>peak) peak=$86+0
  steps+=$4; miss+=$11
  if ($9=="intermediate") {mid++; nodes+=($40-$41)}
  if ($9=="repeat") rep++
  if ($15!="" && (gap=="" || $15+0>gap)) gap=$15
  if ($16!="" && (gpu=="" || $16+0>gpu)) gpu=$16
  if ($23!="" && (step=="" || $23+0>step)) step=$23
  if ($25!="" && (render=="" || $25+0>render)) render=$25
  if ($22=="low_match") low++
  if ($33>350) large++
  if ($35!="" && (near=="" || $35+0<near)) near=$35
  if ($36!="") move+=$36
  if ($46!="") {comp++; changes+=$46}
  hits+=$48; saved+=$49; created+=$51; files+=$53
  if ($19>0) snow++
}
END {flush()}
