#!/bin/bash
# Greenboot asks at every start (#147, #490): does OV DJ Engine answer? If not, twice over, the kit goes back to the version it had.
# A kit that was never set up has no engine to ask: that is no fault of an update.
port=${OVDJ_KIT_PORT:-5270}
within=${OVDJ_CHECK_SECONDS:-90}
if [ ! -e "${OVDJ_READY:-/var/lib/ovdj-kit/ready}" ]; then echo "OV DJ is not set up yet"; exit 0; fi
end=$((SECONDS + within))
while [ $SECONDS -lt $end ]; do
    if (
        exec 3<>"/dev/tcp/127.0.0.1/$port" || exit 1
        printf 'HELLO 0.1 greenboot\r\n' >&3
        read -r -t 5 answer <&3 && [[ $answer == "201 HELLO OK"* ]]
    ) 2>/dev/null; then echo "OV DJ Engine answers"; exit 0; fi
    sleep 1
done
echo "OV DJ Engine did not answer within $within s"
exit 1
