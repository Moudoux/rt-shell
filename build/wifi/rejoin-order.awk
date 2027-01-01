# per association: sequence after "associated with" until 12 events or the next association
function flush() { if (n) printf "r%-3s %s %-8s %s\n", r, t, (bad ? "REASON15" : "ok"), s; n=0; s=""; bad=0 }
/rejoin-trace: round/ { flush(); r=$NF }
/assoc: associated with/ { flush(); n=1; t=$3 }
/reason code 15/ { if (n) bad=1 }
n && n<16 && /send EAPOL/ { s=s " Q"; n++ }
n && n<16 && /port=.*mp_wr_bitmap/ { s=s " TX"; n++ }
n && n<16 && /DNLD_CMD: 0x5e/ { s=s " KEY"; n++ }
n && n<16 && /CMD_RESP: 0x805e/ { s=s " keyack"; n++ }
END { flush() }
