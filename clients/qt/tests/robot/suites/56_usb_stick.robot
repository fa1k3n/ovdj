*** Settings ***
Documentation     The songs of a USB stick in the box's socket (#616): in the desk's library while the stick is in; pulled out, what plays from it
...               stops with a warning, and its songs are missing until it is back.
Library           ../UsbStick.py
Resource          ../resources/common.resource
Suite Setup       Start With A Stick
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Keywords ***
Start With A Stick
    ${music}=    Make Venue Music Folder
    Set Suite Variable    ${MUSIC}    ${music}
    Make A USB Stick    RINK    Mål/Åskväder.wav    pause/Organ.wav
    Make A USB Stick    UPDATE    OV-DJ-1.1.ovdj-update
    Start OV DJ Desktop    --media    ${music}
    OVCP Send    LOADBG 1-60 club/blue-line

*** Test Cases ***
Its Songs Are In The Library
    [Tags]    RP-220    DC-64
    Go To    tracks
    Type Into    media-search    åskväder
    Should Not Be Visible    media-song-0
    Put The Stick In    RINK    ${MUSIC}
    Wait Until Keyword Succeeds    8s    0.2s    Should Be Visible    media-song-0
    The Stick Is Only Read
    Take Screenshot    stick-library
    OVCP Send    LOADBG 1-50 "USB/RINK/Mål/Åskväder"
    OVCP Send    LOADBG 1-50 "USB/RINK/pause/Organ"

Pulled Out While It Plays
    [Tags]    RP-220    DC-102
    Go To    in-game
    Click    ovcp-pad-1-50
    Text Should Be    ovcp-np-title    Åskväder
    Pull The Stick Out    ${MUSIC}
    Text Should Contain    ovcp-warning    The USB stick was pulled out, and Åskväder stopped    timeout=8s
    Text Should Not Contain    ovcp-pad-state-1-50    PLAYING
    Text Should Contain    ovcp-pad-state-1-50    MISSING
    Take Screenshot    stick-out
    Click    ovcp-warning
    # the computer's own songs play as before
    Click    ovcp-pad-1-60
    Text Should Be    ovcp-np-title    Blue Line

Back Again
    [Tags]    RP-220
    Put The Stick In    RINK    ${MUSIC}
    Wait Until Keyword Succeeds    8s    0.2s    Text Should Not Contain    ovcp-pad-state-1-50    MISSING
    Click    ovcp-pad-1-50
    Text Should Be    ovcp-np-title    Organ
    OVCP Send    STOP 1-50
    Pull The Stick Out    ${MUSIC}

A Stick With An Update Is No Music
    [Tags]    RP-220    RP-198
    Put The Stick In    UPDATE    ${MUSIC}
    Go To    tracks
    Type Into    media-search    ovdj
    Should Not Be Visible    media-song-0
    Pull The Stick Out    ${MUSIC}
