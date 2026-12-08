# Each restart uses the same corner, approach speed, and slick tires.
case "$SURFACE" in
  dry) water=0 ;;
  wet) water=75 ;;
  *) exit 2 ;;
esac
printf '%s %s %s %s %s\n' 42 320 -81 slick "$water"
