import type { en } from './en';

export const vi: typeof en = {
  add: 'Thêm ảnh',
  addTitle: 'Thêm ảnh',
  library: 'Chọn từ thư viện',
  camera: 'Chụp ảnh',
  remove: 'Xoá ảnh',
  main: 'Ảnh chính',
  makeMain: 'Đặt làm ảnh chính',
  cameraDeniedTitle: 'Quyền máy ảnh đang tắt',
  cameraDeniedBody: 'Hãy cho phép truy cập máy ảnh trong Cài đặt để chụp ảnh.',
  errors: {
    NETWORK: 'Tải lên thất bại. Hãy kiểm tra kết nối.',
    PHOTOS_MAX: 'Bạn có thể có tối đa 9 ảnh.',
    PHOTO_INVALID: 'Ảnh quá nhỏ hoặc không được hỗ trợ.',
    INVALID_ORDER: 'Không lưu được thứ tự mới. Vui lòng thử lại.',
  },
  gallery: {
    title: 'Thư viện ảnh',
    intro: 'Thư viện chứa tối đa {{max}} ảnh. Ảnh đầu tiên được hiển thị trước.',
  },
};
