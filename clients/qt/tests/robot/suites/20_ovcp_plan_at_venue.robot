*** Settings ***
Documentation     A game's way from the venue to the DJ's home and back (#177, #178, #179), with real files and two computers:
...               the venue saves its list to a stick, the game is planned at home with Spotify simulated, saved to the
...               stick, and loaded at the venue, where its own files play.
Resource          ../resources/common.resource
Suite Setup       The Venue Saves Its List
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Keywords ***
The Venue Saves Its List
    ${music}=    Make Venue Music Folder
    VAR    ${MUSIC}    ${music}    scope=SUITE
    Go To Computer    venue
    Plug In USB Stick    DJ STICK
    Start OV DJ Desktop    --media    ${music}    --spotify-sim
    Go To Setup    venues
    Type Into    venue-name    Brinken
    Text Should Be    venue-save-0    Save to DJ STICK    timeout=5s
    Click    venue-save-0
    Text Should Contain    venue-note    Saved 2 songs

Log In To Spotify
    Click    spotify-login
    ${page}=    Wait Until Keyword Succeeds    3s    0.1s    Client Opened Page
    ${state}=    Evaluate    re.search("state=([^&]+)", $page).group(1)    modules=re
    Type Into    spotify-paste    http://127.0.0.1:8898/login?code=abc&state=${state}
    Click    spotify-paste-done
    Text Should Contain    spotify-status    Logged in

Plan
    [Arguments]    ${search}    ${pick}    ${from}
    Type Into    media-search    ${search}
    Click    media-song-0
    Click    venue-song-find
    Click    venue-song-track-${pick}-pick
    Text Should Contain    venue-song-says    you picked
    Type Into    media-in    ${from}
    Press Key    Return    item=media-in
    Click    media-lane-1-60
    Press Key    E    item=view-tracks

*** Test Cases ***
A Game Is Planned At Home And Saved To The Stick
    [Tags]    DC-84
    Go To Computer    home
    Start OV DJ Desktop    --spotify-sim
    Go To Setup    spotify
    Log In To Spotify
    Go To Setup    venues
    Click    venue-read-0
    Text Should Contain    footer-venue    Planning for Brinken
    Go To    tracks
    # one heard in a version as long as the venue's file, one in a longer one, and one the venue does not have
    Plan    blue line    0    0:03.0
    Plan    red line    2    0:05.0
    Type Into    media-search    https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC
    Text Should Be    media-song-0    Sim 4uLU6h 1
    Click    media-song-0
    Click    media-lane-1-60
    Press Key    E    item=view-tracks
    OVCP Log Should Contain    → LOADBG 1-60 spotify:track:4uLU6hMCjMI75M1A2tKUQC
    Go To    gametype
    Click    gt-saveas
    Type Into    gt-saveas-name    Final 3
    Text Should Contain    gt-save-venue    Planned for Brinken
    Text Should Be    gt-pad-1-60-songs    3 songs
    Take Screenshot    plan-save
    Click    gt-save-stick-0
    Text Should Contain    toast    Saved Final 3 to DJ STICK

At The Venue Its Own Files Play
    [Tags]    DC-84
    # the file has another name since: it is known by what is in it
    Rename File    ${MUSIC}/club/blue-line.wav    ${MUSIC}/club/blue-line-2026.wav
    Go To Computer    venue
    Start OV DJ Desktop    --media    ${MUSIC}    --spotify-sim
    Go To    gametype
    Click    gt-load
    Text Should Be    gt-stick-0    Final 3    timeout=5s
    Take Screenshot    plan-load
    Click    gt-stick-0
    Text Should Contain    gametype-check    Red Line
    Text Should Contain    gametype-uncovered    1 song is from Spotify
    Should Not Be Visible    gametype-missing
    Click    gametype-confirm
    Text Should Be    gametype-preview-head    Loaded
    Take Screenshot    plan-loaded
    OVCP Send    PLAY 1-60
    OVCP Log Should Contain    "clip":"club/blue-line-2026"
    OVCP Send    STOP 1-60 MIX 0
    Go To    planning
    Take Screenshot    plan-setlist

The Points Set At Home Came Along Or Are To Be Checked
    [Tags]    DC-84
    Go To    tracks
    Type Into    media-search    blue line
    Click    media-song-0
    Text Should Be    start-value    In 0:03.0
    Should Not Be Visible    check-points
    Type Into    media-search    red line
    Click    media-song-0
    Text Should Contain    check-points-says    another length
    Text Should Be    start-value    In 0:00.0
    Take Screenshot    plan-check
    Click    check-points-ok
    OVCP Log Should Contain    → POINTS club/red-line CHECKED
    Should Not Be Visible    check-points

A Spotify Song No File Covers Is Marked
    [Tags]    DC-84
    Type Into    media-search    sim 4uLU6h
    Click    media-song-0
    Item Property Should Be    edit-from    away    true
    Text Should Contain    edit-facts    not at the venue
