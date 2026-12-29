# Compare consecutive normal 1x game steps, skipping the extra display rows.
# A blank change flag means no preceding comparable outdoor sample.
BEGIN {
    FS=OFS=","
    print "time_s","area","decision","player_step","turn_deg","line_hit","sphere_push","raw_radius","radius_delta","display_radius","candidate","applied","chip_x","chip_y","tiles","covers","fading","set_changed","opacity_only","models","missed" > data
}
NR==1 { next }
$20!="1x" || $21!="field" || $22=="fast" || $4>1 { prev=0; next }
$4!=1 { next }
{
    setchange=fade=""
    if ($109!="" && $110!="") {
        field++
        if (prev && $22=="midpoint" && $1-last<50000) {
            setchange=($114!=ids)
            fade=(!setchange && $115!=opacity)
            sets+=setchange; fades+=fade; pairs++
        }
        ids=$114; opacity=$115; last=$1
        prev=($22=="midpoint")
    } else prev=0
    if ($118!="") candidates++
    applied+=$119
    if ($116>350) outward++
    print sprintf("%.6f",$1/1e6),$108,$22,$36,$32/1000,$89,$90,$92,$116,$117,$118,$119,$109,$110,$111,$112,$113,setchange,fade,$17,$11 > data
}
END {
    close(data)
    printf "Follow camera at 1x. %d outward changes above 350 units, %d eligible steps, %d adjusted steps. See terrain.csv.\n",outward,candidates,applied
    printf "Outdoor terrain. %d samples, %d comparable pairs, %d selection changes, %d opacity changes with stable selection.\n",field,pairs,sets,fades
}
