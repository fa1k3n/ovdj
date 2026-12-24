*** Settings ***
Documentation     A song whose file is taken out of the music folder (#217): the shortcut says so, and a press goes past it.
Library           OperatingSystem
Resource          ../resources/common.resource
Suite Setup       Start With Two Songs
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Keywords ***
Start With Two Songs
    ${music}=    Make Venue Music Folder
    Set Suite Variable    ${MUSIC}    ${music}
    Start OV DJ Desktop    --media    ${music}
    OVCP Send    LOADBG 1-60 club/blue-line
    OVCP Send    LOADBG 1-60 club/red-line
    OVCP Send    LOADBG 1-50 club/blue-line

*** Test Cases ***
A Shortcut Says That Its Song Is Missing And Plays The Next
    [Tags]    DC-23    RP-41
    Text Should Be    ovcp-pad-song-1-60    Blue Line
    Remove File    ${MUSIC}/club/blue-line.wav
    Text Should Be    ovcp-pad-state-1-60    SKIPS 1 MISSING    timeout=10s
    Text Should Be    ovcp-pad-song-1-60    Red Line
    # nothing else on this one: it says so, and so does a press
    Text Should Be    ovcp-pad-state-1-50    MISSING
    Text Should Be    ovcp-pad-song-1-50    Blue Line
    Take Screenshot    missing
    Click    ovcp-pad-1-50
    Text Should Contain    ovcp-toast    its song is not in the music folder
    Click    ovcp-pad-1-60
    Text Should Contain    ovcp-pad-state-1-60    PLAYING
    Text Should Be    ovcp-np-title    Red Line
