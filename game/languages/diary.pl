sub matches_event {
    my ($query, $note, $lap) = @_;
    my $text = lc($note);
    for my $token (split /\s+/, lc($query)) {
        next if $token eq "";
        if ($token =~ /^lap:(\d+)$/) {
            return 0 if $lap != $1;
        } elsif ($token eq "pit") {
            return 0 unless $text =~ /pit|servicing|fitted|rejoined/;
        } else {
            return 0 if index($text, $token) == -1;
        }
    }
    return 1;
}
