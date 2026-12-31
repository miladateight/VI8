# vi8-bindings.pl native-bindings.example.ini vi8-bindings.ini : VI8's own default keys, made from the module's default file
use strict; use warnings; local $/; open my $i, '<:raw', $ARGV[0] or die; my $t = <$i>; $t =~ s/\r\n/\n/g;
my %set = (
  'INPUT_FRONTEND_ACCEPT' => 'Mouse1, Enter', 'INPUT_CURSOR_ACCEPT' => 'Mouse1, Enter',
  'INPUT_FRONTEND_CANCEL' => 'Mouse2, Backspace', 'INPUT_CURSOR_CANCEL' => 'Mouse2, Backspace',
  'INPUT_QUICK_THROW_AIM' => 'none, G',
  'INPUT_VEH_HORN' => 'none, H', 'INPUT_VEH_PUSHBIKE_BELL' => 'none, H',
  'INPUT_VEH_HEADLIGHT_NEXT' => 'none, L',
  'BlinkerLeft' => 'Q', 'BlinkerRight' => 'E',
  'INPUT_VEH_OPEN_VEHICLE_MENU' => 'none, R',
  'INPUT_VEH_TOGGLE_HOOK_ATTACH' => 'none, J', 'VehicleCannon' => 'J',
  'A' => 'Space, Enter', 'B' => 'Ctrl, Backspace',
  (map { ("Axis INPUT_VEH_${_}_PITCH_UD" => 'Numpad5, Numpad8, Down, Up', "Axis INPUT_VEH_${_}_PITCH_UP_ONLY" => 'Numpad5, Numpad8, Down, Up', "Axis INPUT_VEH_${_}_PITCH_DOWN_ONLY" => 'Numpad5, Numpad8, Down, Up',
          "Axis INPUT_VEH_${_}_ROLL_LR" => 'Numpad6, Numpad4, Right, Left', "Axis INPUT_VEH_${_}_ROLL_LEFT_ONLY" => 'Numpad6, Numpad4, Right, Left', "Axis INPUT_VEH_${_}_ROLL_RIGHT_ONLY" => 'Numpad6, Numpad4, Right, Left') } qw(FLY PLANE)),
);
for my $k (sort keys %set) { my $n = () = $t =~ /^\Q$k\E = .*$/mg; die "$k: $n" if $n != 1; $t =~ s/^(\Q$k\E) = .*$/$1 = $set{$k}/m }
# (The comments that name the keys VI8 has elsewhere.)
$t =~ s/\A.*?\n(?=# Actions that read the right stick)//s or die;
$t = <<'H' . $t;
# VI8's keyboard and mouse. The launcher's Controls page writes this file; it can be edited by hand too, also while the
# game runs. After JF PC Native Controls by jfmmm and its contributors (GPL-3.0, git.gtahub.st/jfmmm/jf-pc-native-controls).
#
#   F enter / exit      E interact, grab       R reload, attack       Left mouse fire, punch with bare hands
#   Q cover, eat        Space jump, block      Shift sprint           Ctrl stealth            Tab weapon wheel
#   C look behind       V camera               G quick throw          M map                   Caps Lock ability
#   Alt character       Z minimap (hold: camera menu, with V cinematic, Space next camera, Q / E its tabs)
#   At the wheel: Q / E turn signals, T high beam, L headlights, H horn, R (hold) radio and vehicle settings
#   In the air: W / S throttle, A / D yaw, the arrows (or the numpad) pitch and roll      Middle mouse phone
#
# Each line: <controller button> = <key>, <key>, ... ("none, <key>" on an action: not the button's keys as well.)
# Keys: letters, digits, Space, Shift, Ctrl, Alt, Tab, Enter, Esc, Backspace, Up, Down, Left, Right, Numpad0 to Numpad9,
# Mouse1 (left), Mouse2 (right), Mouse3 (middle), Mouse4, Mouse5, WheelUp, WheelDown, or 0x.. key codes. Shift+, Ctrl+ or
# Alt+ before a key: only with that held. An Axis line takes its plus key and its minus key, then a second of each.

H
$t =~ s/(?<=\n)# Aircraft, classic PC keys: yaw A \/ D, pitch Numpad 8[^\n]*\n/# Aircraft: yaw A \/ D, pitch and roll on the arrows and the numpad (8 nose down, 5 nose up, 4 \/ 6 roll).\n/;
$t =~ s{here \(fired by H, no headlights\)}{here (no headlights)}; $t =~ s{and in a vehicle the headlights.\.}{and in a vehicle the horn's.}; $t =~ s{headlights: H does}{headlights: L does}; $t =~ s{^(INPUT_ITEM_HAND_SWAP) = .*$}{$1 = WheelUp, WheelDown}m;
open my $o, '>:raw', $ARGV[1] or die; print $o $t;
