# readme.pl : writes README.md (English), README.fa.md, README.de.md and README.ar.md from one frame and the texts in tools/readme/*.txt
# (a line "@name" begins a text). So all four say the same and look the same.
use strict; use utf8; local $/; binmode STDOUT, ':utf8';
my %lang = (en => 'English', fa => 'فارسی', de => 'Deutsch', ar => 'العربية'); my %file = (en => 'README.md', map { $_ => "README.$_.md" } qw(fa de ar));
for my $l (qw(en fa de ar)) { open my $h, '<:utf8', "tools/readme/$l.txt" or die $l; my %t = <$h> =~ /^@(\w+)\n(.*?)\n(?=@|\z)/msg; s/\s+\z// for values %t;
  my $T = sub { $t{$_[0]} // die "$l: no $_[0]\n" }; my ($open, $close) = $l =~ /fa|ar/ ? ("<div dir=\"rtl\">\n\n", "\n\n</div>\n") : ('', "\n");
  my $langs = join ' &nbsp;·&nbsp; ', map { $_ eq $l ? "<b>$lang{$_}</b>" : "<a href=\"$file{$_}\">$lang{$_}</a>" } qw(en fa de ar);
  my $nav = join ' &nbsp;·&nbsp; ', map { my ($id, $name) = split /=/; "<a href=\"#$id\">$name</a>" } split /\n/, $T->('nav');
  my $badge = sub { "https://img.shields.io/$_[0]style=for-the-badge&labelColor=170d26&color=$_[1]" }; my $line = "<p align=\"center\"><img src=\"art/line.svg\" alt=\"\" width=\"100%\"></p>";
  my $head = sub { "$line\n\n<a id=\"$_[0]\"></a>\n\n## ".$T->($_[1]) };
  my $out = <<X;
<p align="center"><img src="art/iran.svg" alt="Iran" width="92"></p>

<p align="center">$langs</p>

<p align="center"><img src="art/banner.svg" alt="VI8" width="100%"></p>

<p align="center">
  <a href="https://github.com/miladateight/VI8/releases/latest"><img src="@{[$badge->('github/v/release/miladateight/VI8?label=download&', 'ff5f86')]}" alt="Download"></a>
  <a href="https://github.com/miladateight/VI8/releases"><img src="@{[$badge->('github/downloads/miladateight/VI8/total?label=downloads&', 'ff7a6a')]}" alt="Downloads"></a>
  <img src="@{[$badge->('badge/Windows-10%20%7C%2011%20x64-ff8a4c?', 'ff8a4c')]}" alt="Windows 10, 11 x64">
  <img src="@{[$badge->('badge/Rust-core-ffa24d?', 'ffa24d')]}" alt="Rust">
  <a href="LICENSE"><img src="@{[$badge->('badge/licence-GPL--3.0-ffc15e?', 'ffc15e')]}" alt="GPL-3.0"></a>
</p>

<p align="center"><b>$nav</b></p>

$open@{[$T->('intro')]}

@{[$open ? '> ⚠️ ' : "> [!IMPORTANT]\n> "]}@{[$T->('important')]}

<p align="center"><img src="art/launcher.jpg" alt="VI8" width="92%"></p>

@{[$head->('what', 'what_title')]}

@{[$T->('what')]}

@{[$head->('speed', 'speed_title')]}

@{[$T->('speed')]}

<p align="center"><img src="art/speed.svg" alt="FPS" width="100%"></p>

@{[$T->('speed_note')]}

@{[$head->('download', 'download_title')]}

@{[$T->('download')]}

@{[$head->('start', 'start_title')]}

@{[$T->('start')]}

@{[$head->('pc', 'pc_title')]}

@{[$T->('pc')]}

@{[$head->('how', 'how_title')]}

```mermaid
flowchart LR
@{[$T->('diagram')]}
  classDef a fill:#221436,stroke:#ff5f86,color:#fff5f8
  class T,C,G,S,D,U,P,M a
```

@{[$T->('how')]}

@{[$head->('build', 'build_title')]}

@{[$T->('build')]}

```powershell
cargo build --release --locked -p vi8-runtime --bin vi8-runtime --target x86_64-pc-windows-msvc
```

@{[$head->('thanks', 'thanks_title')]}

@{[$T->('thanks')]}$close
X
  # Without a measurement (art/speed.svg) there is no word of speed.
  unless (-e "art/speed.svg") { $out =~ s{<p align="center"><img src="art/line.svg"[^\n]*\n\n<a id="speed">.*?(?=<p align="center"><img src="art/line.svg")}{}s; $out =~ s{<a href="#speed">.*?</a> &nbsp;·&nbsp; }{} }
  $out =~ s/\n+\z/\n/; open my $o, '>:raw:utf8', $file{$l}; print $o $out; my $v = () = $out =~ /VODKA/g; print "$file{$l}: ", length $out, " characters, VODKA $v time(s)\n" }
