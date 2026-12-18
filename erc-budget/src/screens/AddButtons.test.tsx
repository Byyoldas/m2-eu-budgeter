/**
 * Every list screen shows exactly one "add" button: the empty-state card's
 * while the list is empty, then the header's once there is at least one item.
 */

import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen } from '@testing-library/react';
import { useProjectStore } from '../store/projectStore';
import { Personnel } from './Personnel';
import { Equipment } from './Equipment';
import { Travel } from './Travel';
import { OtherCosts } from './OtherCosts';
import { Subcontracting } from './Subcontracting';

vi.mock('@tauri-apps/plugin-shell', () => ({ open: vi.fn() }));
vi.mock('../ipc/commands', () => ({
  addPersonnelRole: vi.fn(), updatePersonnelRole: vi.fn(), deletePersonnelRole: vi.fn(), previewRoleCost: vi.fn(),
  addEquipmentItem: vi.fn(), updateEquipmentItem: vi.fn(), deleteEquipmentItem: vi.fn(), previewEquipmentDepreciation: vi.fn(),
  addTrip: vi.fn(), updateTrip: vi.fn(), deleteTrip: vi.fn(), previewTripCost: vi.fn(), getCountries: vi.fn().mockResolvedValue([]),
  addOtherCost: vi.fn(), updateOtherCost: vi.fn(), deleteOtherCost: vi.fn(), removeCfsItem: vi.fn(),
  addSubcontractingItem: vi.fn(), updateSubcontractingItem: vi.fn(), deleteSubcontractingItem: vi.fn(),
}));

const props = { onNext: vi.fn(), onBack: vi.fn() };

const screens = [
  { name: 'Personnel', ui: <Personnel {...props} />, header: '+ Add Role', first: '+ Add First Role', key: 'personnel_roles' },
  { name: 'Equipment', ui: <Equipment {...props} />, header: '+ Add Item', first: '+ Add First Item', key: 'equipment_items' },
  { name: 'Travel', ui: <Travel {...props} />, header: '+ Add Trip', first: '+ Add First Trip', key: 'trips' },
  { name: 'Other Costs', ui: <OtherCosts {...props} />, header: '+ Add Item', first: '+ Add First Item', key: 'other_cost_items' },
  { name: 'Subcontracting', ui: <Subcontracting {...props} />, header: '+ Add Item', first: '+ Add First Item', key: 'subcontracting_items' },
] as const;

describe('single Add button per list screen', () => {
  beforeEach(() => {
    useProjectStore.setState({ summary: null });
  });

  for (const s of screens) {
    it(`${s.name}: only the empty-state button while the list is empty`, () => {
      render(s.ui);
      expect(screen.getByText(s.first)).toBeTruthy();
      expect(screen.queryByText(s.header)).toBeNull();
    });
  }
});
