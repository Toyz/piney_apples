import os,shutil,subprocess,tempfile,sys,json
from pathlib import Path
kit=Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory(prefix="clock test ") as temp:
 t=Path(temp)
 d=t/'PineyDeckBeacon'
 shutil.copytree(kit,d,ignore=shutil.ignore_patterns('piney-game','piney-build'))
 source=t/'piney-apples-data/game'; source.mkdir(parents=True)
 def make_game(v):
  (source/'infection.disc').write_text('old data')
  (source/'chunks.pak').write_text('original contents')
  (source/'stamp.txt').write_text('data = %s\npack = 2\n'%v)
 make_game(36)
 data=t/'fake user'
 preview=data/'piney-deck-preview'
 src=preview/'memcard/slot1'; src.mkdir(parents=True)
 (src/'save').write_text('test')
 (preview/'settings.toml').write_text('custom')
 store=data/'piney-deck-clock'
 dst=store/'beacon-profile/memcard/slot1'
 game=d/'lib/piney-game'
 build=d/'lib/piney-build'
 build.write_text("""#!/usr/bin/env python3
from pathlib import Path
import os,sys
assert sys.argv[1]=='--out'
out=Path(sys.argv[2]); src=Path(sys.argv[3])
assert out!=src.parent and src.read_text()=='old data'
(out/'infection.disc').write_text('upgraded')
if os.getenv('TEST_FAIL'):sys.exit(1)
(out/'chunks.pak').write_text('copied')
(out/'stamp.txt').write_text('data = 37\\npack = 2\\n')
""")
 game.write_text("""#!/usr/bin/env python3
from pathlib import Path
import os,sys,json
def value(flag):return sys.argv[sys.argv.index(flag)+1]
assert 'data = 37' in (Path(value('--game'))/'stamp.txt').read_text()
if os.getenv("EXPECT_VANILLA"):
 assert not any(v.startswith("--deck-") for v in sys.argv)
 assert all(k not in os.environ for k in ("PINEY_SHADOW_SCALE","PINEY_DECK_CACHE_MIB","PINEY_REDRAW_CSV"))
 assert '--card' in sys.argv
 sys.exit(0)
assert '--deck-snow' in sys.argv and '--deck-paced' in sys.argv and '--deck-camera' in sys.argv
assert os.environ['PINEY_DECK_CACHE_MIB']=='1024'
assert '--deck-anchor' in sys.argv
assert '--deck-ripple' in sys.argv and '--deck-journal' in sys.argv
if os.getenv('CHECK_NOLOG'):
 assert all(k not in os.environ for k in ('PINEY_REDRAW_CSV','PINEY_LOAD_CSV','PINEY_ORBIT_TRACE'))
 assert '--trace-field' not in sys.argv and value('--picture-shape')==os.getenv('SHAPE','4:3')
 assert ('--deck-hud' in sys.argv)==(os.getenv('CHECK_NOLOG')=='PlayBeacon')
 sys.exit(0)
assert os.environ['PINEY_ORBIT_TRACE']=='1'
method=Path(os.environ['PINEY_REDRAW_CSV']).parent.name.split('-')[3]
assert '--deck-pivot' in sys.argv and '--deck-observe' not in sys.argv
assert '--deck-shadows' in sys.argv and '--deck-models' in sys.argv
assert '--deck-stride' in sys.argv and '--deck-stride-observe' not in sys.argv
assert '--deck-return' in sys.argv and '--deck-town' in sys.argv and '--deck-glow' in sys.argv
assert '--deck-prism' in sys.argv and ('--deck-hud' in sys.argv)==(method=='beacon')
assert os.getenv('PINEY_SHADOW_SCALE')==os.getenv('EXPECTED_SCALE','2')
assert '--deck-anchor' in sys.argv and '--deck-anchor-observe' not in sys.argv
status='shown'
assert value("--volume")=="1" and value("--renderer")=="modern"
assert value('--deck-rate')=='60'
if '--no-card' not in sys.argv:
 assert Path(value('--card'))==Path(os.environ['PINEY_HOME'])/'memcard/slot1'
 assert '--trace-field' in sys.argv
 assert (Path(os.environ['PINEY_HOME'])/'settings.toml').read_text()=='custom'
else:
 assert '--card' not in sys.argv
assert (Path(os.environ['PINEY_REDRAW_CSV']).parent.parent).name=='results'
Path('args.json').write_text(json.dumps(sys.argv))
r=Path(os.environ['PINEY_REDRAW_CSV'])
with r.open('w') as f:
 print('start_us,interval_us,outside_redraw_us,game_steps,tick_draw_us,acquire_us,present_us,total_us,pose,models_interpolated,missed_slots,rigid_matches,handoff_wait_us,ready_us,finish_interval_us,canvas_gpu_us,model_draws,draws_with_nodes,snow_interpolated,speed,context,decision,step_us,interpolate_us,render_us,feedback_us,tick_cpu_us,slot_late_us,snow_visible,models_matched,arc_models,camera_turn_mdeg,camera_travel,npc_count,nearest_npc_xy,player_travel,no_partner,nonmutual,invalid_matrix,node_candidates,node_matched,shadow_passes,shadow_tris,shadow_width,shadow_height,shadow_changed,upload_hits,reserve_hits,reserve_saved_bytes,upload_new,upload_bytes,file_new,file_bytes,upload_expired,bypassed,evicted,budget_bytes,reserve_charged,reserve_payload,reserve_entries,upload_us,file_us,texture_bytes,ccs_bytes,pipelines,vertices,follow_target_step,retry_status,strict_matched,retry_matched,retry_static,retry_us,ff_presses,ff_mode,skin_recovered,skin_no_partner,skin_nonmutual,skin_invalid,shadow_casts,shadow_rebuilt,shadow_static,shadow_missing_or_duplicate,shadow_rejected,shadow_changed_passes,shadow_unpaired,shadow_us,partial_retry,camera_calls,line_hit,sphere_push,correction_units,final_radius,room_lights,light_draw_calls,light_again_calls,first_pattern,first_alpha4096,root_rejected,joint_rejected_draws,first_joint_model,first_joint_index,first_joint_reason,stride_eligible,stride_applied,player_dust_requests,player_dust_spawned,other_dust_spawned,area_kind,chip_x,chip_y,ground_tiles,covers,fading,terrain_ids,terrain_opacity,radius_delta,display_radius,return_candidate,return_applied,desired_distance,cleared_contact,target_travel,view_dot,line_poly,sphere_poly,sphere_offset,smoke_requests,npc_slots_moved,npc_max_step,chat_live,chat_slots_moved,chat_max_shift,glows_visible,glows_matched,glows_alpha,glows_motion,glows_applied,paw_seen,paw_paired,paw_changed,status_seen,status_paired,status_changed,cursor_seen,cursor_paired,cursor_changed,other_sprites,spell_runs,skill_starts,anchor_ambiguous,anchor_us,mac_anu_object_mask,skill_updates,effect_draws,circles,ring_seen,ring_paired,ring_changed,water_seen,water_paired,water_changed,chest_casts,chest_paired,chest_rebuilt,bubble_seen,bubble_paired,bubble_changed,pickup_seen,pickup_paired,pickup_changed,reflection_seen,reflection_paired,reflection_changed,ambient_requests,flare_requests,spark_requests,ambient_pairs,ambient_patterns,ambient_alpha,smoke_seen,smoke_paired,smoke_changed,cloud_seen,cloud_paired,cloud_changed,mist_seen,mist_paired,mist_changed,smoke_enter,smoke_leave,smoke_motion,smoke_alpha,smoke_active,smoke_oldest,smoke_max_life,smoke_fading,other_row_plus_one_1,other_row_plus_one_2,other_row_plus_one_3,other_row_plus_one_4,cast_foe_seen,cast_foe_ambiguous,cast_foe_alpha,cast_foe_unsafe,cast_foe_static,cast_foe_rebuilt,cast_dying_seen,cast_dying_ambiguous,cast_dying_alpha,cast_dying_unsafe,cast_dying_static,cast_dying_rebuilt,cast_npc_seen,cast_npc_ambiguous,cast_npc_alpha,cast_npc_unsafe,cast_npc_static,cast_npc_rebuilt,cast_object_seen,cast_object_ambiguous,cast_object_alpha,cast_object_unsafe,cast_object_static,cast_object_rebuilt,cast_party_seen,cast_party_ambiguous,cast_party_alpha,cast_party_unsafe,cast_party_static,cast_party_rebuilt,cast_other_seen,cast_other_ambiguous,cast_other_alpha,cast_other_unsafe,cast_other_static,cast_other_rebuilt,aim_seen,aim_paired,aim_changed,attack_seen,attack_paired,attack_changed,health_seen,health_paired,health_changed,broken_seen,broken_paired,broken_changed,protect_seen,protect_paired,protect_changed,chat_expired,chat_unlisted,chat_no_point,chat_layout,chat_window,chat_label,lens_seen,lens_paired,lens_changed,gate_seen,gate_paired,gate_material,gate_changed,field_pairs,field_alpha,field_uv,field_changed',file=f)
 for i in range(240):
  p='intermediate' if i%2 else 'original'
  mark=int(i in (100,115,200))
  which='toggle' if i==200 else 'hold' if mark else ''
  print(f'{16684*i},16684,1000,{i%2},6000,80,500,15000,{p},30,0,17,5000,10000,{45000 if i==162 else 16684},8000,206,18,{90 if i%2 else 0},1x,field,midpoint,4000,1000,500,0,4800,9,98,190,160,2400,85,7,820,45,4,2,0,18,13,1,50,128,64,{i%2},9,1,1024,2,1200,1,1000,5,0,0,1073741824,65536,1024,1,5,3,2000000,500000,5,10000,6,{status},12,47,30,110,{mark},{which},2,3,1,1,7,5,1,0,1,1,0,452,1,1,1,0,21,800,4,1,0,12,1638,0,1,5,7,midpoint,1,0,1,1,0,1,17,16,113,6,2,s{i//8},a{i//4},800,800,580,{1},1950,1,2.3,0.99,90,91,8,2,5,6,1,1,2,4,3,2,1,1,2,1,{1},3,2,0,1,1,0,9,2,1,0,70,15,3,24,1,4,3,1,3,2,1,4,2,1,1,1,1,4,3,2,1,1,0,5,2,1,3,2,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1',file=f)
""")
 import hashlib
 cache_name="stride-v37-"+hashlib.sha256(build.read_bytes()).hexdigest()
 for x in (game,build):x.chmod(0o644)
 env=dict(os.environ,HOME=str(t),XDG_DATA_HOME=str(data),PINEY_NO_DIALOG='1')
 env.pop('PINEY_GAME_DIR',None)
 def run(name='PlayControl',args=(),ok=True,**extra):
  p=subprocess.run(['bash',str(d/(name+'.sh')),*args],cwd=t,env={**env,**extra},capture_output=True,text=True)
  assert (p.returncode==0)==ok,(p.stdout[-350:],p.stderr)
  if not ok:return p.stderr
  assert '120 snow midpoints' not in p.stdout
  assert '9600 model draws in 60 poses' in p.stdout and '1 gaps above 33 ms' in p.stdout and '60 snow midpoints' in p.stdout
  assert '240 restores' in p.stdout and '60 changes' in p.stdout,p.stdout[-1200:]
  timeline=max((d/'results').glob('*/timeline.csv'),key=lambda f:f.stat().st_mtime_ns)
  import csv,zipfile
  if shutil.which('zip') and shutil.which('unzip'):
   with zipfile.ZipFile(d/(timeline.parent.name+'.zip')) as z:
    assert z.testzip() is None
    assert all(f.startswith('results/'+timeline.parent.name+'/') for f in z.namelist())
    assert {'summary.txt','beacon.csv','redraw.csv','effects.csv','movement.csv'} <= {Path(f).name for f in z.namelist()}
  rows=list(csv.DictReader(timeline.open()))
  assert len(rows)==4 and sum(int(r['redraws']) for r in rows)==240
  assert sum(int(r['reserve_hits']) for r in rows)==240 and max(float(r['max_gap_ms']) for r in rows)==45
  assert sum(int(r['shadow_changes']) for r in rows)==120 and all(r['nearest_npc_xy']=='820' for r in rows)
  for fname,field,value in [('stride.csv','node_index','7'),('lights.csv','first_alpha4096','1638'),('turns.csv','correction_units','21')]:
   vals=list(csv.DictReader((timeline.parent/fname).open()))
   assert len(vals)==120 and vals[-1][field]==value
  terrain=list(csv.DictReader((timeline.parent/'terrain.csv').open()))
  assert len(terrain)==120 and terrain[-1]['applied']=='1'
  assert sum(int(r['set_changed'] or 0) for r in terrain)==29,terrain[:2]
  movements=list(csv.DictReader((timeline.parent/'movement.csv').open()))
  assert len(movements)>100 and movements[0]['line_poly']=='90' and movements[0]['glows_applied']=='1'
  effects=list(csv.DictReader((timeline.parent/'effects.csv').open()))
  assert effects[-1]['water_changed']=='1' and effects[-1]['chest_casts']=='4'
  assert effects[-1]['cast_other_rebuilt']=='1' and effects[-1]['smoke_seen']=='1'
  assert effects[-1]['pickup_changed']=='2' and effects[-1]['bubble_changed']=='1' and effects[-1]['ambient_alpha']=='1'
  assert len(effects)==120 and effects[-1]['paw_changed']=='1' and effects[-1]['skill_updates']=='3'
  assert '120 steps with moving NPC slots, 120 steps with active chat slots, 120 chat shifts, 240 smoke requests.' in p.stdout,p.stdout[-450:]
  camera=timeline.parent/'camera.csv'
  retry=list(csv.DictReader(camera.open()))
  assert len(retry)==240 and retry[-1]['status']==('would_show' if 'Strict' in name else 'shown')
  assert retry[-1]['retry_matches']=='47' and retry[-1]['retry_us']=='110'
  taps=list(csv.DictReader((timeline.parent/'markers.csv').open()))
  assert [t['kind'] for t in taps]==['double','single'],taps
  focus=list(csv.DictReader((timeline.parent/'focus.csv').open()))
  assert focus[0]['pickup_changed']=='100'
  assert len(focus)==2 and focus[0]['field_steps_3s']=='50' and focus[1]['field_steps_3s']=='90',focus
  assert focus[0]['chest_casts']=='200' and focus[0]['ring_changed']=='50'
  assert taps[0]['mode']=='hold' and taps[1]['mode']=='toggle'
  rows=list(csv.DictReader((timeline.parent/'before-taps.csv').open()))
  assert len(rows)==300 and all(float(r['relative_ms'])<0 for r in rows)
  assert sum(int(r['marker']== '1') for r in rows)==100
  assert 'Double-tap' in p.stdout+p.stderr or name.startswith('Try')
  return json.loads((d/'args.json').read_text())
 assert 'Could not prepare' in run(ok=False,TEST_FAIL='1')
 assert not dst.exists() and not (store/cache_name).exists() and not list(store.glob('.stage-*'))
 clock=store/'profile/memcard/slot1'
 clock.mkdir(parents=True)
 (clock/'save').write_text('newer')
 (store/'profile/settings.toml').write_text('custom')
 cache=store/'cache-profile/memcard/slot1'
 cache.mkdir(parents=True)
 (cache/'save').write_text('newest')
 (store/'cache-profile/settings.toml').write_text('custom')
 pivot=store/'pivot-profile/memcard/slot1'
 pivot.mkdir(parents=True)
 (pivot/'save').write_text('pivot copy')
 (store/'pivot-profile/settings.toml').write_text('custom')
 shadow=store/'shadow-profile/memcard/slot1'
 shadow.mkdir(parents=True)
 (shadow/'save').write_text('shadow copy')
 (store/'shadow-profile/settings.toml').write_text('custom')
 scenery=store/'scenery-profile/memcard/slot1'
 scenery.mkdir(parents=True)
 (scenery/'save').write_text('scenery copy')
 (store/'scenery-profile/settings.toml').write_text('custom')
 stride=store/'stride-profile/memcard/slot1'
 stride.mkdir(parents=True)
 (stride/'save').write_text('stride copy')
 (store/'stride-profile/settings.toml').write_text('custom')
 prior=store/'return-profile/memcard/slot1';prior.mkdir(parents=True)
 (prior/'save').write_text('return copy')
 (store/'return-profile/settings.toml').write_text('custom')
 latest=store/'journal-profile/memcard/slot1';latest.mkdir(parents=True)
 prism=store/'prism-profile/memcard/slot1';prism.mkdir(parents=True)
 (prism/'save').write_text('prism copy')
 ember=store/'ember-profile/memcard/slot1';ember.mkdir(parents=True)
 (ember/'save').write_text('ember copy')
 (store/'ember-profile/settings.toml').write_text('custom')
 a=run('PlayBeacon')
 assert dst.joinpath('save').read_text()=='ember copy'
 assert all(k in a for k in ['--deck-gate','--deck-hud','--deck-field-fx','--deck-water-time','--deck-water-fine'])
 subprocess.run(['bash',str(d/'PlayVanilla.sh')],cwd=t,env={**env,'EXPECT_VANILLA':'1'},check=True,capture_output=True)
 for scale in '1234':
  a=run('PlayBeacon',('Shadows'+scale+'x','StockBubbles'),EXPECTED_SCALE=scale)
  assert '--deck-no-bubbles' in a
 assert (ember/'save').read_text()=='ember copy'
 shutil.rmtree(store/'beacon-profile')
 shutil.rmtree(store/'ember-profile')
 (store/'prism-profile/settings.toml').write_text('custom')
 a=run()
 assert dst.joinpath('save').read_text()=='prism copy'
 dst.joinpath('save').write_text('ember progress')
 a=run('PlayBeacon')
 assert prism.joinpath('save').read_text()=='prism copy' and dst.joinpath('save').read_text()=='ember progress'
 shutil.rmtree(store/'beacon-profile')
 shutil.rmtree(store/'prism-profile')
 (latest/'save').write_text('journal copy')
 (store/'journal-profile/settings.toml').write_text('custom')
 a=run()
 assert dst.joinpath('save').read_text()=='journal copy'
 assert latest.joinpath('save').read_text()=='journal copy'
 shutil.rmtree(store/'beacon-profile')
 shutil.rmtree(store/'journal-profile')
 a=run()
 assert dst.joinpath('save').read_text()=='return copy'
 assert a[a.index('--render-scale')+1]=='3'
 for flag,ft,tm in [('',True,True),('FineOnly',True,False),('TimeOnly',False,True),('StockWater',False,False)]:
  a=run('PlayBeacon',('Wide',flag) if flag else ('Wide',))
  assert ('--deck-water-fine' in a)==ft and ('--deck-water-time' in a)==tm
 a=run('PlayControl')
 assert '--deck-journal' in a and '--deck-hud' not in a and '--deck-gate' not in a and '--deck-owners' in a and '--deck-ember' in a and '--deck-water-fine' in a and '--deck-water-time' in a
 a=run('PlayBeacon',('Wide',))
 assert '--deck-ember' in a and '--deck-owners' in a
 a=run('PlayBeacon',('OwnersOnly',))
 assert '--deck-ember' not in a and '--deck-owners' in a
 a=run('PlayBeacon',('SmokeOnly','FineShadows'),EXPECTED_SCALE='2')
 assert '--deck-ember' in a and '--deck-owners' not in a
 start=set((d/'results').iterdir())
 for cmd in ['PlayBeacon','PlayControl']:
  for shape in ('4:3','wide'):
   arg=['Wide','NoLog'] if shape=='wide' else ['NoLog']
   subprocess.run(['bash',str(d/(cmd+'.sh')),*arg],cwd=t,env={**env,'PINEY_REDRAW_CSV':'SHOULD_NOT_EXIST','PINEY_LOAD_CSV':'IGNORE','CHECK_NOLOG':cmd,'SHAPE':shape},check=True,capture_output=True)
 assert start==set((d/'results').iterdir())
 assert (prior/'save').read_text()=='return copy'
 shutil.rmtree(store/'return-profile')
 shutil.rmtree(store/'beacon-profile')
 a=run()
 assert dst.joinpath('save').read_text()=='stride copy'
 shutil.rmtree(store/'beacon-profile')
 shutil.rmtree(store/'stride-profile')
 a=run()
 assert '--deck-steady'  in a and '--deck-motion' in a and dst.joinpath('save').read_text()=='scenery copy' and (store/cache_name/'infection.disc').read_text()=='upgraded'
 assert (source/'infection.disc').read_text()=='old data' and (source/'chunks.pak').read_text()=='original contents'
 dst.joinpath('save').write_text('progress')
 a=run('PlayBeacon',TEST_FAIL='1')
 assert '--deck-steady' in a and '--deck-motion' in a and clock.joinpath('save').read_text()=='newer' and cache.joinpath('save').read_text()=='newest' and (dst/'save').read_text()=='progress' and (src/'save').read_text()=='test'
 a=run('PlayBeacon',('2',))
 assert '--card' in a and a[a.index('--render-scale')+1]=='2'
 print('Version 36 to 37 staging, simulated failure, profile copy and resume, wide, NoLog, motion data, summary and both flags passed.')
 run('PlayControl')
 run('PlayBeacon')
 assert (pivot/'save').read_text()=='pivot copy'
 shutil.rmtree(store/'beacon-profile')
 assert scenery.joinpath('save').read_text()=='scenery copy'
 shutil.rmtree(store/'scenery-profile')
 run()
 assert dst.joinpath('save').read_text()=='shadow copy'
 shutil.rmtree(store/'beacon-profile')
 assert shadow.joinpath('save').read_text()=='shadow copy'
 shutil.rmtree(store/'shadow-profile')
 run()
 assert dst.joinpath('save').read_text()=='pivot copy'
 shutil.rmtree(store/'beacon-profile')
 shutil.rmtree(store/'pivot-profile')
 run()
 assert dst.joinpath('save').read_text()=='newest'
 shutil.rmtree(store/'beacon-profile')
 shutil.rmtree(store/'cache-profile')
 run()
 assert dst.joinpath('save').read_text()=='newer'
 shutil.rmtree(store/'beacon-profile')
 shutil.rmtree(store/'profile')
 run()
 assert dst.joinpath('save').read_text()=='test'
 shutil.rmtree(store)
 make_game(37)
 a=run('PlayBeacon')
 assert (store/cache_name/'infection.disc').read_text()=='upgraded'
 assert Path(a[a.index('--game')+1]).resolve()==store/cache_name
 assert dst.exists()
 shutil.rmtree(store)
 legacy=store/'game-v37'
 shutil.copytree(source, legacy)
 shutil.rmtree(source)
 assert "Could not prepare" in run('PlayBeacon',ok=False,TEST_FAIL='1')
 assert not (store/cache_name).exists() and not list(store.glob('.stage-*'))
 a=run('PlayBeacon')
 assert Path(a[a.index('--game')+1]).resolve()==store/cache_name
 assert (legacy/'infection.disc').read_text()=='old data'
 assert (legacy/'chunks.pak').read_text()=='original contents'
 a=run('PlayBeacon',TEST_FAIL='1')
 build.write_text(build.read_text()+'\n# new generator\n')
 b=run('PlayBeacon')
 assert Path(a[a.index('--game')+1])!=Path(b[b.index('--game')+1])
 assert (store/cache_name/'infection.disc').read_text()=='upgraded'
 assert (legacy/'infection.disc').read_text()=='old data'
 print("PASS v37 source rebuild, cache-only start, rollback, cache reuse and builder change.")
