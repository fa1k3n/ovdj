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
    RCP Send    LOADBG 1-60 club/blue-line
    RCP Send    LOADBG 1-60 club/red-line
    RCP Send    LOADBG 1-50 club/blue-line

*** Test Cases ***
A Shortcut Says That Its Song Is Missing And Plays The Next
    [Tags]    DC-23    RP-41
    Text Should Be    rcp-pad-state-1-60    CUED
    Text Should Be    rcp-pad-song-1-60    Blue Line
    Remove File    ${MUSIC}/club/blue-line.wav
    Text Should Be    rcp-pad-state-1-60    SKIPS 1 MISSING    timeout=10s
    Text Should Be    rcp-pad-song-1-60    Red Line
    # nothing else on this one: it says so, and so does a press
    Text Should Be    rcp-pad-state-1-50    MISSING
    Text Should Be    rcp-pad-song-1-50    Blue Line
    Take Screenshot    missing
    Click    rcp-pad-1-50
    Text Should Contain    rcp-toast    its song is not in the music folder
    Click    rcp-pad-1-60
    Text Should Contain    rcp-pad-state-1-60    PLAYING
    Text Should Be    rcp-np-title    Red Line
