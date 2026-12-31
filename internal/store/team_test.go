package store

import "testing"

func TestTeamRoleRules(t *testing.T) {
	if !UserCanManageTeam("owner") || !UserCanManageTeam("admin") || UserCanManageTeam("member") {
		t.Fatal("UserCanManageTeam rules changed unexpectedly")
	}
	if !UserCanManageRoles("owner") || UserCanManageRoles("admin") || UserCanManageRoles("member") {
		t.Fatal("UserCanManageRoles rules changed unexpectedly")
	}
	if !UserCanInviteRole("owner", "admin") || !UserCanInviteRole("owner", "member") {
		t.Fatal("owner should be able to invite admin and member")
	}
	if UserCanInviteRole("owner", "owner") {
		t.Fatal("invites must not grant owner")
	}
	if UserCanInviteRole("admin", "admin") || !UserCanInviteRole("admin", "member") {
		t.Fatal("admin should only invite members")
	}
	if UserCanInviteRole("member", "member") {
		t.Fatal("members must not invite")
	}
	if !UserCanRemoveMember("owner", "owner") || !UserCanRemoveMember("owner", "admin") || !UserCanRemoveMember("owner", "member") {
		t.Fatal("owner should be able to remove all roles (last-owner protection is separate)")
	}
	if UserCanRemoveMember("admin", "owner") || UserCanRemoveMember("admin", "admin") || !UserCanRemoveMember("admin", "member") {
		t.Fatal("admin should only remove members")
	}
	if UserCanRemoveMember("member", "member") {
		t.Fatal("members must not remove anyone")
	}
	if ValidInviteRole("owner") || !ValidInviteRole("admin") || !ValidInviteRole("member") {
		t.Fatal("only admin/member are assignable roles")
	}
}
