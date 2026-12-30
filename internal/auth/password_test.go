package auth

import "testing"

func TestPasswordRoundTrip(t *testing.T) {
	hash, err := HashPassword("correct horse battery staple")
	if err != nil {
		t.Fatalf("HashPassword: %v", err)
	}
	if !VerifyPassword("correct horse battery staple", hash) {
		t.Fatal("valid password did not verify")
	}
	if VerifyPassword("wrong password", hash) {
		t.Fatal("wrong password verified")
	}
	if VerifyPassword("correct horse battery staple", "not-a-hash") {
		t.Fatal("malformed hash verified")
	}
}

func TestHashUsesRandomSalt(t *testing.T) {
	first, _ := HashPassword("password123")
	second, _ := HashPassword("password123")
	if first == second {
		t.Fatal("identical passwords produced identical hashes")
	}
}

func TestValidatePassword(t *testing.T) {
	if ValidatePassword("short") == nil {
		t.Fatal("expected weak password to fail")
	}
	if err := ValidatePassword("longenough"); err != nil {
		t.Fatalf("unexpected error: %v", err)
	}
}
