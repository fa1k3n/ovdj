*** Settings ***
Documentation     A box (#664): the desktop app talks to it encrypted, remembers its key, and sends nothing to what has another one. The real
...               engine, with the encrypted ports that a box has, on this computer's own address on the network.
Resource          ../resources/common.resource
Suite Setup       Start OV DJ Desktop
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Test Cases ***
A Box Is Paired With Encrypted
    [Tags]    DC-187
    Restart OVCP Server As A Box
    ${there}=    OVCP Address
    Go To Setup    server
    Type Into    server-url    ${there}
    Click    btn-connect
    Should Be Visible    pair-dialog
    ${pin}=    The Servers PIN
    Type Into    pair-pin    ${pin}
    Click    pair-go
    Text Should Be    server-status    Connected to ${there}
    ${kept}=    What Is Kept Of The Pairing
    Should Match Regexp    ${kept}    "key": ?"[0-9a-f]{64}"

On Somebody Elses Network It Stays Paired And Encrypted
    [Tags]    DC-187
    # plain text gets no answer there: what connects now is encrypted
    Restart OVCP Server As A Box    own=no
    ${there}=    OVCP Address
    Text Should Be    server-status    Connected to ${there}    timeout=15s
    Should Not Be Visible    pair-dialog
    Stop Client
    Start Client
    Text Should Be    ovcp-conn    Connected

With Another Key It Is Asked Whether It Is The Same
    [Tags]    DC-188
    Restart OVCP Server As A Box    own=no    new_key=yes
    Should Be Visible    stranger-dialog    timeout=15s
    Text Should Be    stranger-title    Is this the same OV DJ Engine?
    Keys Are In    stranger-cancel
    Take Screenshot    stranger
    Press Key    Escape
    Should Not Be Visible    stranger-dialog
    Text Should Contain    offline-text    is not the one this computer paired with
    Take Screenshot    stranger-away
    Click    offline-banner
    Click    stranger-pair
    # the server knows this computer still, but not over a connection with a new key: the token is not sent
    Should Be Visible    pair-dialog    timeout=15s
    Should Not Be Visible    stranger-dialog
    ${pin}=    The Servers PIN
    Type Into    pair-pin    ${pin}
    Click    pair-go
    Should Not Be Visible    pair-dialog
    Text Should Be    ovcp-conn    Connected

*** Keywords ***
Keys Are In
    [Arguments]    ${name}
    ${has}=    Has The Keys    ${name}
    Should Be True    ${has}
