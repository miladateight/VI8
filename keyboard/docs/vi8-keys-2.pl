# vi8-keys-2.pl : run with perl -i over vi8-bindings.ini after vi8-bindings.pl: the keys that stood on one another until 0.2.1, apart
my %new=('INPUT_HUD_QUICK_SELECT_NEXT_ITEM'=>'none, WheelDown','INPUT_HUD_QUICK_SELECT_PREV_ITEM'=>'none, WheelUp','WheelTab'=>'Mouse2','INPUT_HUD_QUICK_SELECT_NEXT_WHEEL'=>'none, Mouse2','INPUT_VEH_OPEN_VEHICLE_MENU'=>'none, N','INPUT_TAG_TARGET'=>'none, Mouse3','INPUT_DETONATE'=>'none, K');
while(<>){ if(/^(\w+)\s*=/ && $new{$1}){ my $n=$1; s/=.*?(\r?)$/= $new{$n}$1/; $seen{$n}=1;}
 s/R \(hold\) radio and vehicle settings/N (hold) radio and vehicle settings/;
 s/^# Weapon wheel \(Tab held\): the wheel cycles the items of the pointed slice\. Names found by a memory scan\./# Weapon wheel (Tab held) and a car's trunk: only the scroll wheel cycles the items of the pointed slice, not the mouse\n# buttons, which select and switch the tab (they did both, so the parachute or ammo came up in place of the gun)./;
 s/^# Switch between Weapons \/ Items tabs \(default: Mouse2 \/ RMB, E\)\./# Switch between Weapons \/ Items tabs (right mouse. Not E: that is the radio's volume there)./;
 s/^# Hold Q for the vehicle settings: radio, on demand, car settings \(a controller's held D-pad/# Hold N for the vehicle settings: radio, on demand, car settings (a controller's held D-pad/;
 s/^# Left\)\. No key for next station\./# Left). A key of its own: R is the reload and many missions' prompts. No key for next station./;
 s/^# The vehicle menu \(Q held:/# The vehicle menu (N held:/;
 s/^# The same in a vehicle, where Q held opens the vehicle settings\./# The same in a vehicle, where Q is the turn signal./;
 s/^# Tagging a person seen through the binoculars: left mouse, not the right arrow \(a controller's D-pad right\)\./# Tagging a person seen through the binoculars or a scope: middle mouse. Not left mouse, which fires the rifle./;
 print;
 if(/^INPUT_VEH_OPEN_VEHICLE_MENU/){print "# Getting a gun out at the wheel: the weapon wheel's key, not Q (a controller's RB), which is the turn signal.\nINPUT_DRAW_WEAPON_DRIVING = none, Tab\n"}
 if(/^INPUT_LOOT2/){print "# Picking up a weapon from the ground: E as well. It was on Tab (a controller's LB), which the weapon wheel and the trunk have.\nINPUT_PICKUP = none, E\n"}
 if($.==2){print "# VI8 keys: 2\n"}
}
