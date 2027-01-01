package customobjects

import (
	"context"
	"fmt"
	"sort"
	"sync"
	"time"
)

type memoryRepository struct {
	mu      sync.Mutex
	objects map[string]Object
	fields  map[string]Field
	records map[string]Record
	seq     int
}

func newMemoryRepository() *memoryRepository {
	return &memoryRepository{
		objects: map[string]Object{},
		fields:  map[string]Field{},
		records: map[string]Record{},
	}
}

func (m *memoryRepository) nextID(prefix string) string {
	m.seq++
	return fmt.Sprintf("%s-%d", prefix, m.seq)
}

func cloneStringMap(source map[string]any) map[string]any {
	if source == nil {
		return map[string]any{}
	}
	clone := make(map[string]any, len(source))
	for key, value := range source {
		clone[key] = value
	}
	return clone
}

func (m *memoryRepository) ListObjects(ctx context.Context, workspaceID string) ([]Object, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	objects := make([]Object, 0)
	for _, object := range m.objects {
		if object.WorkspaceID != workspaceID {
			continue
		}
		count := 0
		for _, record := range m.records {
			if record.WorkspaceID == workspaceID && record.ObjectID == object.ID {
				count++
			}
		}
		object.RecordCount = count
		objects = append(objects, object)
	}
	sort.Slice(objects, func(i, j int) bool {
		if objects[i].CreatedAt.Equal(objects[j].CreatedAt) {
			return objects[i].Name < objects[j].Name
		}
		return objects[i].CreatedAt.After(objects[j].CreatedAt)
	})
	return objects, nil
}

func (m *memoryRepository) CreateObject(ctx context.Context, workspaceID, name, slug string) (Object, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	for _, object := range m.objects {
		if object.WorkspaceID == workspaceID && object.Slug == slug {
			return Object{}, ErrDuplicate
		}
	}
	now := time.Now().UTC()
	object := Object{
		ID: m.nextID("obj"), WorkspaceID: workspaceID, Name: name, Slug: slug,
		CreatedAt: now, UpdatedAt: now,
	}
	m.objects[object.ID] = object
	return object, nil
}

func (m *memoryRepository) GetObject(ctx context.Context, workspaceID, objectID string) (Object, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	object, ok := m.objects[objectID]
	if !ok || object.WorkspaceID != workspaceID {
		return Object{}, ErrNotFound
	}
	count := 0
	for _, record := range m.records {
		if record.WorkspaceID == workspaceID && record.ObjectID == objectID {
			count++
		}
	}
	object.RecordCount = count
	return object, nil
}

func (m *memoryRepository) DeleteObject(ctx context.Context, workspaceID, objectID string) error {
	m.mu.Lock()
	defer m.mu.Unlock()
	object, ok := m.objects[objectID]
	if !ok || object.WorkspaceID != workspaceID {
		return ErrNotFound
	}
	for id, field := range m.fields {
		if field.WorkspaceID == workspaceID && field.ObjectID == objectID {
			delete(m.fields, id)
		}
	}
	for id, record := range m.records {
		if record.WorkspaceID == workspaceID && record.ObjectID == objectID {
			delete(m.records, id)
		}
	}
	delete(m.objects, objectID)
	return nil
}

func (m *memoryRepository) objectExistsLocked(workspaceID, objectID string) bool {
	object, ok := m.objects[objectID]
	return ok && object.WorkspaceID == workspaceID
}

func (m *memoryRepository) ListFields(ctx context.Context, workspaceID, objectID string) ([]Field, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	if !m.objectExistsLocked(workspaceID, objectID) {
		return nil, ErrNotFound
	}
	fields := make([]Field, 0)
	for _, field := range m.fields {
		if field.WorkspaceID == workspaceID && field.ObjectID == objectID {
			field.Options = append([]string(nil), field.Options...)
			if field.ReadRoles == nil {
				field.ReadRoles = []string{}
			} else {
				field.ReadRoles = append([]string(nil), field.ReadRoles...)
			}
			if field.WriteRoles == nil {
				field.WriteRoles = []string{}
			} else {
				field.WriteRoles = append([]string(nil), field.WriteRoles...)
			}
			fields = append(fields, field)
		}
	}
	sort.Slice(fields, func(i, j int) bool {
		if fields[i].Position == fields[j].Position {
			return fields[i].Name < fields[j].Name
		}
		return fields[i].Position < fields[j].Position
	})
	return fields, nil
}

func (m *memoryRepository) CreateField(ctx context.Context, workspaceID, objectID string, input fieldInput) (Field, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	if !m.objectExistsLocked(workspaceID, objectID) {
		return Field{}, ErrNotFound
	}
	position := 0
	for _, field := range m.fields {
		if field.WorkspaceID == workspaceID && field.ObjectID == objectID {
			if field.FieldKey == input.FieldKey {
				return Field{}, ErrDuplicate
			}
			if field.Position+1 > position {
				position = field.Position + 1
			}
		}
	}
	field := Field{
		ID: m.nextID("field"), WorkspaceID: workspaceID, ObjectID: objectID,
		Name: input.Name, FieldKey: input.FieldKey, FieldType: input.Type,
		Options: append([]string(nil), input.Options...), Required: input.Required,
		Position:   position,
		ReadRoles:  append([]string(nil), input.ReadRoles...),
		WriteRoles: append([]string(nil), input.WriteRoles...),
	}
	m.fields[field.ID] = field
	return field, nil
}

func (m *memoryRepository) DeleteField(ctx context.Context, workspaceID, objectID, fieldID string) error {
	m.mu.Lock()
	defer m.mu.Unlock()
	field, ok := m.fields[fieldID]
	if !ok || field.WorkspaceID != workspaceID || field.ObjectID != objectID {
		return ErrNotFound
	}
	delete(m.fields, fieldID)
	return nil
}

func (m *memoryRepository) ListRecords(ctx context.Context, workspaceID, objectID string) ([]Record, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	if !m.objectExistsLocked(workspaceID, objectID) {
		return nil, ErrNotFound
	}
	records := make([]Record, 0)
	for _, record := range m.records {
		if record.WorkspaceID == workspaceID && record.ObjectID == objectID {
			record.Data = cloneStringMap(record.Data)
			records = append(records, record)
		}
	}
	sort.Slice(records, func(i, j int) bool {
		if records[i].CreatedAt.Equal(records[j].CreatedAt) {
			return records[i].ID < records[j].ID
		}
		return records[i].CreatedAt.After(records[j].CreatedAt)
	})
	return records, nil
}

func (m *memoryRepository) CreateRecord(ctx context.Context, workspaceID, objectID string, data map[string]any) (Record, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	if !m.objectExistsLocked(workspaceID, objectID) {
		return Record{}, ErrNotFound
	}
	now := time.Now().UTC()
	record := Record{
		ID: m.nextID("rec"), WorkspaceID: workspaceID, ObjectID: objectID,
		Data: cloneStringMap(data), CreatedAt: now, UpdatedAt: now,
	}
	m.records[record.ID] = record
	return record, nil
}

func (m *memoryRepository) DeleteRecord(ctx context.Context, workspaceID, objectID, recordID string) error {
	m.mu.Lock()
	defer m.mu.Unlock()
	record, ok := m.records[recordID]
	if !ok || record.WorkspaceID != workspaceID || record.ObjectID != objectID {
		return ErrNotFound
	}
	delete(m.records, recordID)
	return nil
}

var _ Repository = (*memoryRepository)(nil)

func (m *memoryRepository) UpdateObject(_ context.Context, workspaceID, objectID, name, slug string) (Object, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	object, ok := m.objects[objectID]
	if !ok || object.WorkspaceID != workspaceID {
		return Object{}, ErrNotFound
	}
	for id, other := range m.objects {
		if id != objectID && other.WorkspaceID == workspaceID && other.Slug == slug {
			return Object{}, ErrDuplicate
		}
	}
	object.Name = name
	object.Slug = slug
	object.UpdatedAt = time.Now().UTC()
	m.objects[objectID] = object
	return object, nil
}

func (m *memoryRepository) UpdateField(_ context.Context, workspaceID, objectID, fieldID string, input fieldInput) (Field, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	field, ok := m.fields[fieldID]
	if !ok || field.WorkspaceID != workspaceID || field.ObjectID != objectID {
		return Field{}, ErrNotFound
	}
	field.Name = input.Name
	field.Options = append([]string(nil), input.Options...)
	field.Required = input.Required
	field.ReadRoles = append([]string(nil), input.ReadRoles...)
	field.WriteRoles = append([]string(nil), input.WriteRoles...)
	m.fields[fieldID] = field
	return field, nil
}

func (m *memoryRepository) MoveField(_ context.Context, workspaceID, objectID, fieldID, direction string) error {
	m.mu.Lock()
	defer m.mu.Unlock()
	if !m.objectExistsLocked(workspaceID, objectID) {
		return ErrNotFound
	}
	fields := make([]Field, 0)
	for _, field := range m.fields {
		if field.WorkspaceID == workspaceID && field.ObjectID == objectID {
			fields = append(fields, field)
		}
	}
	sort.Slice(fields, func(i, j int) bool { return fields[i].Position < fields[j].Position })
	index := -1
	for i, field := range fields {
		if field.ID == fieldID {
			index = i
			break
		}
	}
	if index < 0 {
		return ErrNotFound
	}
	neighbor := index
	if direction == "up" && index > 0 {
		neighbor = index - 1
	} else if direction == "down" && index < len(fields)-1 {
		neighbor = index + 1
	}
	a, b := fields[index], fields[neighbor]
	a.Position, b.Position = b.Position, a.Position
	m.fields[a.ID] = a
	m.fields[b.ID] = b
	return nil
}

func (m *memoryRepository) GetRecord(_ context.Context, workspaceID, objectID, recordID string) (Record, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	record, ok := m.records[recordID]
	if !ok || record.WorkspaceID != workspaceID || record.ObjectID != objectID {
		return Record{}, ErrNotFound
	}
	record.Data = cloneStringMap(record.Data)
	return record, nil
}

func (m *memoryRepository) UpdateRecord(_ context.Context, workspaceID, objectID, recordID string, data map[string]any) (Record, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	record, ok := m.records[recordID]
	if !ok || record.WorkspaceID != workspaceID || record.ObjectID != objectID {
		return Record{}, ErrNotFound
	}
	record.Data = cloneStringMap(data)
	record.UpdatedAt = time.Now().UTC()
	m.records[recordID] = record
	record.Data = cloneStringMap(record.Data)
	return record, nil
}
