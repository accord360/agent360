import { NativeSelect, NativeSelectOption } from "@accord360/ui";

export function RegistryChoice({
  label,
  placeholder,
  options,
  value,
  change,
  required = false,
}: {
  label: string;
  placeholder: string;
  options: { key: string; name: string }[];
  value: string;
  change: (key: string) => void;
  required?: boolean;
}) {
  return (
    <label>
      {label}
      <NativeSelect
        required={required}
        value={value}
        onChange={(e) => change(e.target.value)}
      >
        <NativeSelectOption value="">{placeholder}</NativeSelectOption>
        {options.map((i) => (
          <NativeSelectOption key={i.key} value={i.key}>
            {i.name}
          </NativeSelectOption>
        ))}
      </NativeSelect>
    </label>
  );
}
