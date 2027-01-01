package customobjects

// roleAllowed reports whether the acting role may access a field permission
// list. An empty list means every role may access the field.
func roleAllowed(role string, roles []string) bool {
	if len(roles) == 0 {
		return true
	}
	if role == "" {
		return false
	}
	for _, allowed := range roles {
		if allowed == role {
			return true
		}
	}
	return false
}

// fieldReadableBy reports whether the acting role may read the field.
func fieldReadableBy(field Field, role string) bool {
	return roleAllowed(role, field.ReadRoles)
}

// fieldWritableBy reports whether the acting role may write the field.
func fieldWritableBy(field Field, role string) bool {
	return roleAllowed(role, field.WriteRoles)
}

// filterReadableFields keeps only the fields the acting role may read.
func filterReadableFields(fields []Field, role string) []Field {
	visible := make([]Field, 0, len(fields))
	for _, field := range fields {
		if fieldReadableBy(field, role) {
			visible = append(visible, field)
		}
	}
	return visible
}

// filterWritableFields keeps only the fields the acting role may write.
func filterWritableFields(fields []Field, role string) []Field {
	writable := make([]Field, 0, len(fields))
	for _, field := range fields {
		if fieldWritableBy(field, role) {
			writable = append(writable, field)
		}
	}
	return writable
}

// canManageSchema reports whether a role may manage objects, fields, and
// field-level permissions (owners and admins only).
func canManageSchema(role string) bool {
	return role == "owner" || role == "admin"
}

// validFieldRoles reports whether every entry is a known workspace role.
func validFieldRoles(roles []string) bool {
	for _, role := range roles {
		switch role {
		case "owner", "admin", "member":
		default:
			return false
		}
	}
	return true
}
