untyped
// PartyUp in-game chat: "/p ..." messages go to the Steam party instead of the server,
// and party chat + notices are shown in the game chat box. In the lobby, the NETWORK
// chat box at the bottom is party chat.

global function PartyUp_ClientInit

void function PartyUp_ClientInit()
{
	AddCallback_OnPreSendMessage( PartyUp_OnPreSendMessage )
	thread PartyUp_ChatThink()
}

ClClient_PreMessageStruct function PartyUp_OnPreSendMessage( ClClient_PreMessageStruct message )
{
	string text = strip( message.message )
	string rest
	if ( text == "/p" || text == "/party" )
		rest = ""
	else if ( text.find( "/p " ) == 0 )
		rest = strip( text.slice( 3 ) )
	else if ( text.find( "/party " ) == 0 )
		rest = strip( text.slice( 7 ) )
	else if ( !message.isIngame && text != "" )
	{
		// The lobby's NETWORK chat box went to the old Titanfall Network, which is gone.
		// Everything typed there is party chat now.
		message.sendMessage = false
		if ( !PU_Say( text ) )
			PU_LocalNotice( "You're not in a party yet. Pick Party under Networks to start one, then chat here." )
		return message
	}
	else
		return message

	// never send party commands to the game server
	message.sendMessage = false

	switch ( rest.tolower() )
	{
		case "":
		case "help":
			PU_LocalNotice( "/p <message> party chat | /p invite | /p accept | /p leave | /p stay | /p follow" )
			break
		case "invite":
			PU_LocalNotice( "To invite friends: open the menu (Esc), pick Party, then Invite Friends." )
			break
		case "accept":
			if ( !PU_AcceptInvite() )
				PU_LocalNotice( "No pending party invite." )
			break
		case "leave":
			PU_Leave()
			break
		case "stay":
			SetConVarBool( "party_follow", false )
			PU_LocalNotice( "Stopped following the party leader. Type /p follow to turn it back on." )
			break
		case "follow":
			SetConVarBool( "party_follow", true )
			SetConVarInt( "party_follow_reset", GetConVarInt( "party_follow_reset" ) + 1 )
			PU_LocalNotice( "Following the party leader." )
			break
		default:
			if ( !PU_Say( rest ) )
				PU_LocalNotice( "You're not in a party. Open the menu and pick Party, or type /p invite." )
	}

	return message
}

void function PartyUp_ChatThink()
{
	for ( ;; )
	{
		wait 0.25
		for ( ;; )
		{
			string line = PU_PollChat()
			if ( line == "" )
				break

			table chat = DecodeJSON( line )
			if ( !( "msg" in chat ) )
				continue

			string text
			if ( chat.system )
				text = "\x1b[95m[Party] " + chat.msg
			else
				text = "\x1b[111m[Party] " + chat.name + ": \x1b[0m" + chat.msg

			// 0 = the lobby's NETWORK chat box, 1 = the in-match chat box
			NSChatWriteLine( 0, text )
			NSChatWriteLine( 1, text )
		}
	}
}

// ---------------------------------------------------------------- plugin bridge
// PARTYUP is defined by Northstar only when PartyUp.dll loaded (mod.json PluginDependencies).
// Without it the scripts still compile and the menus keep working.
bool function PU_InviteFriends()
{
	#if PARTYUP
		return PartyUp_InviteFriends()
	#else
		return false
	#endif
}

void function PU_Leave()
{
	#if PARTYUP
		PartyUp_Leave()
	#else
	#endif
}

bool function PU_AcceptInvite()
{
	#if PARTYUP
		return PartyUp_AcceptInvite()
	#else
		return false
	#endif
}

bool function PU_Say( string message )
{
	#if PARTYUP
		return PartyUp_Say( message )
	#else
		return false
	#endif
}

string function PU_PollChat()
{
	#if PARTYUP
		return PartyUp_PollChat()
	#else
		return ""
	#endif
}

void function PU_LocalNotice( string text )
{
	#if PARTYUP
		PartyUp_LocalNotice( text )
	#else
	#endif
}
